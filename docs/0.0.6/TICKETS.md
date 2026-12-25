# 0.0.6 — `enum` + Array Library Completion (Tickets)

> Companion to `docs/0.0.6/PLAN.md`.  One card = one unit of work, closed with
> tests.  Decisions D1–D6 referenced here are **settled at planning level**
> (see PLAN §1); a card may reopen one only by adding a new decision entry,
> not by editing it silently.
> **Status: T01–T08 implemented.**

---

## T01 — Keywords + lexer (F1; D6)

- [x] Reserve `enum` in the lexer keyword table
- [x] `TokenKind::Enum` wired through `is_keyword` / `keyword_str` / `Display`
- [x] Reserved-word enforcement: **as-built deviation from the card text** —
      misuse does not stop at the statement/expr entry guards. `enum` joins
      `can_start_stmt` immediately (unlike the 0.0.5 words, which waited for
      their T02) and gets an `Enum` branch in `Parser::reject_keyword_binding_name`
      (the 0.0.5 T02 pattern). **Corrected in T02**: with `parse_enum_decl`
      in place, `enum = 1;` is routed to the enum parser and reports
      `expected identifier, found \`=\`` at the enum-name position (pinned by
      `reject_enum_as_binding_name`), not the keyword message. `enum S { A }`
      inside a block reports the top-level-only error (T02).
- [x] Tests: lexer unit tests (keyword token, metadata incl. the load-bearing
      `to_string()` assertion — `Display` renders keywords via `keyword_str`, so
      a missing arm there is an `unreachable!` panic on user-error paths and the
      catch-all `other` arm makes the omission compile-invisible — and
      prefix-safety: `enums` / `EnumX` / `enum_id` / `enumx` / `Enum` stay
      identifiers) + parser tests (`reject_enum_as_binding_name`; the T01-era
      `enum_decl_not_yet_parseable` was replaced by the T02 parse/reject tests)
      + `tests/lexer/valid/enum_keywords.fln`
      (a *valid* file only — reserving a word never fails tokenization)
- [x] ASI bookkeeping: `TokenKind::Enum` added to the `can_start_stmt` start
      set, the `can_start_stmt_table` yes-list, and `implies_stmt_end_table`.
      Also fixed a pre-existing gap while there: `TokenKind::Struct` had been
      missing from both ASI test tables (`can_start_stmt_table` yes-list,
      `implies_stmt_end_table`) since 0.0.3 V02; both now pin it.

**Depends on**: nothing.
**Refs**: PLAN §3.1, D6.
**Note**: `enum` is a declaration introducer only; it never starts an
expression, so no unary/prefix group changes.
**T02 memo**: no further `can_start_stmt` change is needed for `enum_decl`
(`enum` is already statement-starting); `can_start_stmt_table` and
`implies_stmt_end_table` already assert it. Module-path segments
(`parse_namespace_segment`) accept only `async` / `await` / `channel` among
keywords — if `enum` module members are ever needed, that whitelist is the
place (module files named `enum.fln` are NOT importable in 0.0.6).

---

## T02 — Parser: `enum_decl` + variant patterns (F1/F3; D1/D3)

- [x] AST: `Decl::Enum(EnumDecl { name, variants, span, is_pub })` with
      `EnumVariant { name, payload_types, span }` — ordered variants, each with
      name + payload types; top-level only, trailing comma allowed, no trailing
      semicolon (mirror `parse_struct_decl`). Empty braces are an error (the
      EBNF requires at least one variant)
- [x] `parse_type`: bare identifiers resolve to enums via the registration
      table at typeck (parser emits `Named`, unchanged shape)
- [x] Pattern: `enum_pattern = ident [ "(" ident ")" ]` added to `Pattern` as
      `Pattern::Enum { name, binding, span }` (generalizes `ResultCtor { ctor,
      binding }` — the Result spellings stay untouched and win for `Ok` /
      `Err`). As-built: `binding` is a plain `String`, not `Option<String>` —
      the zero-payload spelling `Variant` is not this pattern at all, it stays
      a `Pattern::Ident` resolved by typeck (T04/T05)
- [x] Constructor expressions need **no parser change**: `Circle(1.5)` parses
      as a call, `Point` as an identifier (typeck resolves, D3)
- [x] Tests: parser valid fixtures (zero/multi-payload decls, trailing comma,
      `when Variant(x)` pattern); invalid (enum inside a function, missing
      variant name, payload without parens, empty enum, two pattern bindings)
      as `tests/parser/{valid,invalid}/enum_*.fln` + parser unit tests;
      resolver/typeck/e2e fixtures pin the downstream "not supported yet"
      behavior until T03–T05 land

**As-built notes (review-driven additions beyond the card):**
- Downstream stopgaps so enum syntax fails loudly instead of compiling
  silently: resolver reports `UnsupportedEnumDeclaration` (with the enum
  name + span) for `Decl::Enum`; typeck reports
  `UnsupportedFeature("enum variant patterns")` for `Pattern::Enum`;
  `lower` rejects a surviving `TypedPatternHir::Error` instead of silently
  leaving the arm's MIR block unterminated (the P0: a `when Foo(x)` arm made
  the enclosing function return early with no diagnostic).
- `parser` `expect()` call sites no longer repeat the `expected ` prefix in
  their message literals (`ParseErrorKind::Expected`'s `Display` supplies it);
  the enum-era messages read `expected \`(\` after variant name, found …`.

**Depends on**: T01.
**Refs**: PLAN §3.2, D3.

---

## T03 — Resolver: visibility + import wiring (F1; D3)

- [x] Enum names join the module export/import machinery (`pub enum`
      importable cross-module, like `pub struct`) — `ExportKind::Enum`
      added; `exports_of_ast` registers the enum name with its visibility
      and its variant names (`ExportDef::enum_variants`, so a cross-module
      constructor path can resolve them); `register_imported_items` skips
      enums like structs (no runtime binding)
- [x] Variant names register in the per-enum namespace; a dotted constructor
      path (`Color.Red`) resolves through the existing module-path rules —
      `ExprHir::EnumCtor` carries the enum name, the variant name and the
      payload types; a call-shaped constructor (`Shape.Circle(1.5)`) reuses
      the existing `Expr::Call` path
- [x] Collision rules: variant vs function/struct/enum name conflicts are
      compile errors at registration (`DuplicateBinding` family) — the
      module table's item map is the collision source of truth (struct and
      enum names never enter the binding scope), plus a per-enum duplicate
      variant check
- [x] Tests: resolver valid (import/pub of enums, dotted constructor paths);
      invalid (private enum access → `PrivateAccess`, name collisions)

**As-built notes (review-driven additions beyond the card):**
- `Hir` gained an `enums: Vec<EnumDeclHir>` table (mirroring `structs`) —
  enums are a type-table input for typeck (T04), not executable code. The
  T02-era `ResolveErrorKind::UnsupportedEnumDeclaration` is removed: it had
  no producer left.
- Enum declarations are collected in a **pre-pass** (`collect_enums`), not
  inline in the main item loop, so a constructor path resolves regardless
  of declaration order — the same forward-reference rule global functions
  follow (a `use before declaration` is legal for a type, as it is for a
  function).
- Payload types obey the struct-field `ref` rule (D1): `enum E { A(ref int) }`
  is a `RefNotAllowedHere` error.
- A **cross-module** constructor (`shapes.Color.Red`) resolves the variant
  name from the module table's export, and the enum must be `pub` — a
  non-`pub` enum reached cross-module is a `PrivateAccess` error. The
  resolver does **not** carry payload types across the module boundary:
  typeck (T04) converts them from the enum's own declaration.
- typeck (T04) does not know `Type::Enum` yet, so an `ExprHir::EnumCtor`
  reaching it reports `UnsupportedFeature("enum constructor ...")` — the
  resolver resolves, typeck defers.

**Depends on**: T02.
**Refs**: PLAN §5 (Resolve row), D3.

---

## T04 — Typeck: registration, constructor typing, payload rules, `RecursiveEnum` (F1/F2; D1/D2)

- [ ] Registration table extends the struct-by-name pattern (enums get ids;
      `Type::Enum(EnumId)` joins `Type`; `is_copy` covers every new variant —
      exhaustive-match test as in 0.0.2 T-immutable)
- [ ] Constructor typing: arity + payload types checked against the
      declaration (`ArityMismatch` / `ArgTypeMismatch` reuse); result type is
      the enum; zero-payload variant as bare identifier resolves like `Ok`
- [ ] Payload storage rules = struct-field rules: `ptr<T>` payload →
      `PtrNotStorable` family; `Future` / `channel` payloads inherit boundary
      rules; owned payloads make the enum owned (D1)
- [ ] **`RecursiveEnum`** (D2): payload type graph may not reach the enum
      being declared — directly, via `box`, or via `[T]` (the
      `RecursiveStruct` cycle check generalized; error carries the full path)
- [ ] No `==` / no `as string` on enums (`UnsupportedCast`; defensive VM
      posture documented in PLAN §6)
- [ ] Tests: typeck valid (Copy enum flows free, owned enum needs move/clone,
      nested enum payloads); invalid (arity/type mismatch, recursive direct /
      via box / via array, `ptr` payload, `clone` misuse, cast)

**Depends on**: T03.
**Refs**: PLAN §3.3, D1, D2.

---

## T05 — Typeck + Lower: `choose` on enums + exhaustiveness (F3; D3)

- [x] Exhaustiveness generalizes the `Result` case: scrutinee
      `Type::Enum(id)` enumerates the registered variants; guard-free arms
      must cover all of them (`ChooseNotExhaustive` names the missing
      variants); `otherwise` short-circuits; guards never count (§10.5 rules
      unchanged)
- [x] Lowering: `DupDeep; EnumIs v; JumpIfTrue arm` chain per variant test,
      then `EnumPayload v i` + `StoreLocal` for the pattern binding — the
      BYTECODE §6.8 Result template generalized
- [x] Guard arms preserve the scrutinee for later arms (same sequence rule as
      the Result-with-guard note in §6.8)
- [x] Tests: typeck (exhaustive / missing variant / guarded-only arm rejected);
      lower (hand-checked bytecode shape for a 2-variant and a 3-variant enum,
      with-guard sequence)

**As-built notes (review-driven additions beyond the card):**

- **Zero-payload variants are `PatternHir::Ident`, not a new pattern form.**
  The parser emits `Pattern::Ident` for a bare `when Point { … }` (PLAN §3.2),
  so typeck must discriminate it: on an enum scrutinee, a name that matches a
  declared variant of that enum (and is not shadowed by a local binding) is a
  variant pattern — `TypedPatternHir::EnumVariant`; otherwise it stays the
  wildcard/identifier binding. Shadowing wins over the variant match, the
  same precedence `resolve_ident` applies on the value side.
- **HIR gap closed: `PatternHir::Enum` had no binding name.** T02's pattern
  carried only the *variant* name, so typeck could not declare the payload
  binding in the arm scope — the guard and the body could not read it (the
  first T05 test run failed with `UndefinedVariable: r`). `PatternHir::Enum`
  now carries `binding_name` alongside `name`; typeck declares the binding
  name (not the variant name) in the arm scope. This is the same shape
  `PatternHir::ResultCtor` already had.
- **New typeck error `EnumPatternMismatch { variant, found }`.** A
  `Variant(..)` pattern on a non-enum scrutinee, on an enum that does not
  declare the variant, or on a zero-payload variant (nothing to bind) is
  reported with the variant name. `PatternTypeMismatch` could not be reused:
  its `pattern` field is `&'static str` and cannot carry a dynamic variant
  name.
- **Lowering shape (the BYTECODE §6.8 template generalized).** The scrutinee
  is *parked* on the stack for the whole `choose`; each variant gets a test
  block `Dup/DupDeep ; EnumIs v ; JumpIfTrue body`. Because
  `JumpIfTrue`/`JumpIfFalse` fall through to the **physically next** block
  (BYTECODE §6.3), the block allocation order encodes the CFG: test blocks
  are allocated first (the chain), then the fallback, then the body blocks.
  Every edge is resolved immediately — no deferred jumps.
- **Guard arms stage the payload instead of moving it.** A guard may fail,
  and a failed guard must leave the parked scrutinee intact for the later
  tests. A guarded `Variant(b)` therefore moves the payload out of a `Dup`
  copy into `b`'s own slot (`Dup ; EnumPayload ; StoreLocal b`) before the
  guard runs, and jumps to the next variant's test when the guard is false.
  The parked scrutinee is consumed only on the guard-success path. This is
  the `for`-over-`Range` staging precedent applied to a pattern binding.
- **`EnumPayload` consumes the enum** (`e -> p`, the `UnwrapOk` analogue),
  so an unguarded payload arm needs no `Pop` before it; a zero-payload
  variant arm has nothing to move and `Pop`s the parked scrutinee.
- **MIR-level instructions only.** `MirInstrKind::EnumIs(u32)` and
  `MirInstrKind::EnumPayload` are introduced here; their bytecodes
  (`EnumNew` 0xCB / `EnumIs` 0xCC / `EnumPayload` 0xCD) and the `enum_defs`
  table are T06. Codegen surfaces a clean deferral for the two new
  instructions (the T04 `enum_lower_deferral` precedent), so no broken
  bytecode can be produced before T06 lands.
- **T02/T04 fixtures retired.** `tests/typeck/invalid/enum_pattern_unsupported.fln`
  and `tests/e2e/invalid/enum_pattern_unsupported.{fln,stderr}` asserted the
  T02-era "unsupported feature" stopgap; T05 replaces them with the real
  `EnumPatternMismatch` diagnostic (the T02 card's promise — "pin the
  downstream 'not supported yet' behavior until T03–T05 land" — is now
  discharged).
- **Out of scope, deliberately:** reading a variant's 2nd/3rd payload inside
  an arm body. The pattern grammar binds one payload (PLAN §3.2 keeps the
  `Ok(x)` one-binding level) and there is no user-visible "read payload i"
  expression yet, so a 2+ payload variant matches but only its first payload
  is reachable. The MIR carries `EnumPayload` without an index operand; T06
  decides the final encoding (D4 fixes `EnumPayload` with a `u16` index
  operand, so T06 adds the operand).
- **Review round (post-merge tightening).** The stack-depth test now runs the
  shared `assert_stack_depths_consistent` validator (unguarded and guarded
  sources) instead of only asserting explicit termination; a new shape test
  pins the flat instruction order — test chain, fallback (`Pop ; Unit`
  defensive pair), then the per-arm `EnumPayload ; StoreLocal` bodies — and
  the guard test additionally requires the staging block to end in
  `JumpIfFalse` with the payload stored before the guard. Two coverage gaps
  closed: a zero-payload variant written with a binding (`when Point(x)`,
  the third `EnumPatternMismatch` trigger) and a 2-payload variant binding
  its first payload. The T04-reserved `EnumVariantEntry.span` was still
  unused after T05 landed, so it was removed — re-add it with a real
  consumer if T06 needs declaration spans.

**Depends on**: T04.
**Refs**: PLAN §3.4, D3.

---

## T06 — Bytecode v6 + codegen + verify (F4; D4)

- [x] Opcodes `EnumNew` (0xCB), `EnumIs` (0xCC), `EnumPayload` (0xCD) —
      encodings and stack effects per PLAN D4 (§5.17); existing instructions
      untouched (BYTECODE §10 rule)
- [x] `enum_defs` appended table: `enum_defs_len: u32` → per enum
      `variant_count: u32` → per variant `payload_count: u32` +
      `payload_count × u8` `FieldTypeTag`; `FieldTypeTag::Enum = 12`;
      read only when `version >= 6`; written through
      `codegen::flnc::{to_bytes, from_bytes}` only
- [x] `MODULE_VERSION = 6`; `READ_VERSIONS = [1, 2, 3, 4, 5, 6]`
- [x] verify: `EnumNew(id)` ↔ `enum_defs[id]` cross-check (forged id →
      `EnumIndexOutOfRange`; payload-count mismatch → format error); Δdepth
      entries for the three opcodes
- [x] Tests: v6 write/read round-trip; v1–v5 fixture decode unchanged; forged
      `EnumNew` / truncated `enum_defs` rejected (verify + flnc errors)

**Depends on**: T04 (needs enum ids and payload counts to emit).
**Refs**: PLAN §7, D4.

---

## T07 — VM: `Value::Enum` + opcode dispatch + std intrinsics (F4/F5; D4/D5)

- [x] `Value::Enum { variant: u16, payload: Box<[Value]> }` — not serialized;
      `clone` deep-copies payloads; `Eq` on an enum is a defensive VM error
      (same posture as struct/array); `Value` `Display` debug rendering
      (value.rs — the card originally said `fmt.rs`, which is the
      runtime-error message formatter and needed no change)
- [x] Dispatch: `EnumNew` / `EnumIs` / `EnumPayload`; defensive errors
      `EnumIndexOutOfRange`, `EnumPayloadMismatch` (variant ≠ operand; payload
      index out of range joins the family)
- [x] std intrinsics (schematic, `std.str.concat` precedent):
      `std.arr.concat([T], [T]) -> [T]`, `std.arr.flatten([[T]]) -> [T]`
      registered in `builtins.rs` (`BuiltinLowering::Intrinsic`), implemented
      in the VM builtin dispatcher
- [x] `InlineIter`: `fold` → `foldl` rename (inline lowering unchanged);
      `foldr` added as a backward index loop (no reverse copy)
- [x] `std/arr.fln` + `std/collection/iter.fln` headers updated (the module
      header is the API contract); all `fold` call sites renamed:
      `tests/std/iter.fln`, `tests/e2e/valid/iter_helpers.fln`,
      `examples/0.0.3/tour`
- [x] Tests: VM unit (enum value clone/move, defensive errors, the
      concat/flatten intrinsics); std tests for concat/flatten/foldl/foldr
      incl. a foldl-vs-foldr associativity differential (`(0-1)-2-3-4` =
      -10 vs `1-(2-(3-(4-0)))` = -2 on `[1,2,3,4]`)

**As-built notes (review-driven additions beyond the card):**
- The VM defensive errors are new `RuntimeErrorKind` variants
  (`EnumIndexOutOfRange(u16)`, `EnumPayloadMismatch { variant_ref }`),
  replacing the T06-era reuse of `StructOutOfRange` / `ResultMismatch` /
  `IndexOutOfRange`; the three T06 VM tests were re-pinned to the new names.
  The verify-side `VerifyError::EnumIndexOutOfRange` keeps its own shape
  (`pc`, `index`) — same name, different type family.
- The enum-value container joins the two deep walks:
  `deep_fork_kind` and `value_has_blocked_channel` recurse into
  `Value::Enum` payloads (typeck already rejects Future/channel/ptr
  payloads — the walks are the forged-bytecode backstops, the same
  posture as `Ok`/`Err`/array/struct).
- `clone` deep-copying payloads needed no code: the derived `Clone` on
  `Box<[Value]>` already copies recursively. Pinned by a unit test
  (structural equality + distinct heap boxes).
- `flatten`'s one-level rule is **typeck-native**: the schematic walk
  binds `T0` through `Array(Array(Var))`, so `[[[int]]]` flattens to
  `[[int]]` (peels one layer; chain `flatten` to go deeper) — the PLAN
  D5 wording "a type error" describes the *element type* mismatch
  (`flatten([int])` is rejected by the substituted-param unify), not a
  depth check.
- `foldr`'s lowering is a countdown loop: `__i` starts at
  `count - 1` (an empty array yields `-1`, failing the head check with
  no special case), the head tests `0 <= __i` (`Le` with the constant
  first — `ord_op` pops `b` then `a`), the step is `ISub`, and the
  accumulator call is `f(elem, acc)` (the D5 reversed order). No
  reverse copy of the source array.
- The builtin-table change (2 additions + 1 rename) shifts every
  subsequent FuncId; the committed v3 fixture was regenerated via
  `cargo test -p fleen-vm --test compat regenerate_fixtures -- --ignored`
  (the documented tool), and the golden-encoding tests needed no change
  (they build their own modules).
- T07 review fixes (post-review): the forged-variant `EnumNew` check got
  its own `EnumVariantOutOfRange { enum_id, variant }` kind so the two
  `EnumNew` refusals carry distinct, actionable messages; the three
  `EnumPayloadMismatch` construction sites collapsed onto one helper;
  `concat` / `flatten` gained the std-level (`tests/std/arr.fln`) and VM
  unit tests the card's checkbox names; the `is_foldr` predicate mirrors
  `is_fold`; the foldl-vs-foldr differential runs on `[1,2,3,4]` with
  init 0 (left `-10` vs right `-2`), not the card's earlier illustrative
  `[1,2,3]`.

**Depends on**: T06; T05 for the lowering the fold rename touches.
**Refs**: PLAN §4, §6, D4, D5.

---

## T08 — Integration matrix + docs sync + version bump (F6; D6)

- [x] E2E fixtures: `tests/e2e/valid/enum_demo.fln` (construct + choose +
      payload use across Copy and owned enums); invalid: non-exhaustive
      choose, recursive enum, `as string` on enum, `==` on enum
- [x] Compatibility: full existing suite green (v1–v5 fixtures, projects,
      std tests) — the rename leaves zero stale `fold` references
- [x] Docs sync:
      - `docs/SYNTAX.ebnf`: `enum_decl` / `enum_pattern`
      - `docs/BYTECODE.md`: §5.17, §9 `enum_defs`, §10 v6 row
      - `docs/DESIGN.md`: §9 enum section, §17 feature table `enum` row,
        §18 roadmap 0.0.6 complete
      - `SPEC.md` (= AGENTS.md/CLAUDE.md symlink target): §13 0.0.6 goal
        paragraph, §14 quick-reference section, §15 table
      - `CHANGELOG.md`: 0.0.6 entry with the explicit breaking set
        {`enum` reserved; `fold` → `foldl`} per D6
- [x] Version bump: workspace `Cargo.toml` → `0.0.6`; `std/VERSION` → `0.0.6`
- [x] Examples: `examples/0.0.6/` (at least one enum demo)
- [x] Release publication (tag/archives) stays the separate step, as in 0.0.3–0.0.5

**Depends on**: T01–T07 all green.
**Refs**: PLAN §10, D6.

---

## Dependency graph

```
T01 → T02 → T03 → T04 → T05 → T07
                    T04 → T06 → T07
T01–T07 → T08
```

T05 and T06 are parallel after T04. T07 is the single merge point (VM consumes
both the opcode set and the lowering shapes). T08 is the gate.

---

## Out of scope reminders (from PLAN §8)

No recursive enums (`RecursiveEnum` stays a compile error), no `==`, no
generic enums, no multi-binding patterns, no serialization of enum values,
no monadic combinators. Any of these needs a new decision entry in PLAN §1
first.


### T08 — Integration fixtures, examples, and the doc/version sync (D6) — DONE

- `tests/e2e/valid/enum_demo.fln` + `.expected`; invalid fixtures
  `enum_choose_not_exhaustive`, `enum_recursive`, `enum_cast`, `enum_eq` (`.fln` +
  `.stderr` + `.exit`), needles verified against the real toolchain.
- `examples/0.0.6/tour` (multi-module: enums, `choose`, `concat`/`flatten`/`foldl`/`foldr`)
  + `tests/enum_case.{fln,expected}` + `examples/0.0.6/README.md`; tour and tests run green.
- Docs synced: `docs/SYNTAX.ebnf`, `docs/BYTECODE.md` (v0.0.6, §2/§3.2/§4.2/§5.17/§6.11/§8/§9/§10),
  `docs/DESIGN.md` (§9.8, §17, §18, composite types), `SPEC.md`/`AGENTS.md`/`CLAUDE.md` (§13/§14/§15),
  `CHANGELOG.md` (0.0.6), `docs/0.0.6/TICKETS.md`. `flnc` version 6 confirmed in
  `fleen-compiler/src/codegen/mod.rs` (`MODULE_VERSION = 6`) and `codegen/flnc.rs`
  (`READ_VERSIONS = [1,2,3,4,5,6]`).
- Version bumped: workspace `Cargo.toml` 0.0.6, `std/VERSION` 0.0.6. T08 complete.

---

> **Annotation (0.1.0 H-T02, appended 2026-12-26 — the text above is the
> unchanged historical record)**: This ticket file defers no item to "0.1.0"
> by name; the items this version's `PLAN.md` deferred under that label were
> split at 0.1.0 planning time — see `docs/0.1.0/PLAN.md §0.1`. Items
> needing generics/traits/closures moved to 0.1.1; items needing no
> abstraction machinery landed in 0.1.0.
