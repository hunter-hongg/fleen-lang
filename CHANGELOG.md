## [0.1.2] - 2026-12-29 (Kiln Kestrel 🪶 · shape & standalone board)

> 0.1.2 lands two independent capabilities: a **shape system** for bounded
> polymorphism (`shape` / `conform` / `[T: Show]` bounds / `x.show()` method
> calls) and a **standalone executable** path (`fleen-run`) that embeds and
> runs compiled bytecode via the Fleen VM. Bytecode stays at the
> content-driven **v10** baseline with zero new opcodes, `FieldTypeTag`
> changes, or table changes, and zero `fleen-verify` / `fleen-vm` changes.
> **0.1.x is not a semver stability promise; 1.0.0 is.** No breaking set
> beyond reserving `shape` and `conform`. Language reference for the
> additions: `lang_docs/0.1.2/{en,zh}/`. S-T01–S-T08 are implemented and
> green; the `v0.1.2` tag and the six target archives are cut, and
> `release/0.1.2/` mirrors the 0.1.1 layout.

### Implemented so far

#### S-T01 – S-T04: shape system
- `shape` declarations and `conform <Target> <Shape>[<Args>]` implementations
  (D1/D2); `shape` and `conform` are reserved keywords; EBNF updated in
  `docs/SYNTAX.ebnf`.
- Type-parameter bounds (`[T: Show]` and `<T: Show>` delimiters both accepted;
  one bound per type parameter, multiple bounded type parameters comma-separated),
  dot method-call resolution `x.show()`, and errors `DuplicateShape` /
  `ShapeBoundNotSatisfied` / `ShapeMethodNotFound` (D3/D4, S-T02/S-T03).
- E2e fixtures for valid/invalid shape cases (S-T04): `shape_eq`, `shape_show`,
  `generic_bound` and `shape_dup`, `shape_missing_conform`, `shape_unknown_method`.

#### S-T05 – S-T08: standalone executable
- `fleen-run` crate (S-T05): one-step compile → `fleen-verify` → `Vm::with_args`
  execute for `<file.fln>` with `--quiet`, `--no-color`, `-- <program_args>`,
  `.fln`-only input, and the `fleen-vm` 0/1/2 exit-code contract plus
  `std.os.exit` pass-through; `examples/0.1.2/hello.fln` pins `Hello, world!`.
- Embedded-bytecode packaging via `build.rs` + `include_bytes!` (S-T06):
  `EMBEDDED_FLNC` and `EMBEDDED_SOURCE` compiled from
  `tests/e2e/valid/standalone_run.fln`, pinned equal to direct compiler output
  and verified on disk and via decode + `fleen-verify`.
- Runtime unpack/execute (S-T07): explicit `fleen-run --embedded [--temp-dir DIR]`
  unpacks to a private `0700` per-run subdirectory, reads back, decodes,
  verifies and runs, then cleans up before exit via an RAII guard (`symlink_metadata`
  removal of only that subdirectory, never the base dir). Cleanup IO failure
  warns on stderr without overriding the program exit code. Bare `fleen-run`,
  `--temp-dir` without `--embedded`, or `--embedded` with `<file.fln>` exit 2.
- Standalone e2e fixtures and docs (S-T08): new `standalone_shape_bounds.fln` and
  `standalone_os_args.fln` (+ `.expected`) alongside `standalone_run.fln` in
  `tests/e2e/valid/`, run by both the `fleen-vm` e2e matrix and
  `fleen-run/tests/standalone_e2e.rs` (also covers `--embedded` `.expected` parity,
  program args, `shape_*` invalid fixtures, and `--temp-dir` pre-existing entry
  preservation). `lang_docs/0.1.2/{en,zh}/` updated to as-built CLI/packaging behavior.


## [0.1.1] - 2026-12-26 (Scaffold Sparrow 🐦 · generics board)

> 0.1.1 lands Fleen's first abstraction machinery: generic functions and
> generic structs (declaration `func f<T>(…)` / `struct S<…>` / call
> `f[T](…)`). Bytecode stays at the content-driven **v10** baseline with
> zero new opcodes, `FieldTypeTag` changes, or table changes (G-T13).
> **0.1.x is not a semver stability promise; 1.0.0 is.** No breaking set:
> no new reserved words, no removed syntax, and every 0.1.0 `.expected`
> output is unchanged (G-T16) except `close_drain.expected`, refreshed in
> G-T03's D12 lexer-pin work with the same channel-close/EOF semantics.
> Language reference for the additions:
> `lang_docs/0.1.1/{en,zh}/`. G-T01–G-T16 are complete (G-T16: full 0.0.7 / 0.1.0
> regression net green; G-T15: valid e2e fixture
> matrix; G-T14: invalid fixture
> matrix; G-T13: zero-change
> bytecode/verify/VM gate pinned; G-T12: lower resolves
> monomorphized instance names through the existing `func_ids` table; G-T11: compile-time
> monomorphization pass and per-instance ownership verdicts; G-T09: parameterized struct
> literals `Pair[int, string] { … }`, `StructApp` field reads, argument-dependent
> Copy verdicts and storable seals; G-T08: argument-driven type-parameter
> inference, all-variant structural unification, explicit `[...]` conflict
> checks, and concrete type-argument tuples recorded on `TypedExprHir::Call`
> for G-T11's monomorphization worklist).

### Implemented so far

#### G-T01 – G-T05: generics foundation
- Generic AST (`TypeParam`, `ExprGenericArgs`), parser (`func f<T>`,
  `struct S<…>`, `f[T](…)`), resolver `ExportDef` arity, and the
  `ExprGenericArgsHir` HIR node.
- D12 regression pins committed; `generic_pin_call_square` moved from
  `invalid/` to `valid/` (G-T06 makes it parseable and resolvable).

#### G-T06: resolver type-param scope + D7
- `func` / `struct` type parameters registered in a declaration-local
  scope (`DuplicateTypeParam` on repeats, mirroring the 0.0.7 enum rule).
- D7: a bare generic function name used as a value is rejected
  (`GenericFunctionValueNeedsArgs`); the instantiated form `id[T]` is
  allowed and carried through as `ExprGenericArgsHir` for G-T07.
- `GenericArgsNotResolvedYet` (the G-T05 placeholder) removed.

#### G-T07: typeck scheme signatures + `Param` conversion + explicit args
- `func_schemes` records `FuncScheme { type_param_names, params, ret }`
  alongside `func_signatures`; the concrete table keeps the scheme's types
  so a call-site arity/shape check sees the right count before G-T11's
  monomorphization substitutes.
- `convert_type` resolves a bare `Named` name against the active
  `param_scope` to `Type::Param(i)`; an applied parameter (`T<int>`) is
  rejected with `TypeParameterTakesNoArgs`.
- Explicit `[...]` arity is checked against the scheme in
  `typeck_generic_args` (`GenericArgArityMismatch`); the substituted
  result is stored on `TypedExprGenericArgsHir.ty`.
- `Type::StructApp(StructInfo, Vec<Type>)` (D4): fully-applied
  parameterized struct; `StructInfo` carries `type_param_count` and
  `field_skeleton`; `build_struct_app` re-runs storable seals on the
  substituted fields. `bytecode.rs` maps `FieldTypeTag::Struct` through
  `StructApp`.
- Resolver fix: `resolve_func_decl` now resolves `ret_type` inside the
  `type_param_scope` block (params and body were already scoped; the
  return type was the gap that left a bare `T` unresolvable).
- Typeck fix: `typeck_func_decl` reuses the already-converted `ret_ty`
  for `TypedFuncDeclHir.ret_type` instead of re-converting after the
  scope is cleared (the old second conversion ran with an empty scope
  and mis-reported `UnknownType` for a legal `Param(i)`).
- D12 pins `generic_pin_func_decl_angle` / `generic_pin_struct_decl_angle`
  now pass typeck and fail at codegen (`no \`main\` function found`);
  their `.stderr` fixtures are updated in place.

#### G-T08: call-site inference + instantiation recording
- `collect_bindings` generalized to one structural unification over every
  `Type` variant (`Tuple`, `App`, `StructApp`, `Map`, `Result`, `Func`,
  `Array`, `Box`, `Ref`, `Future`, `Channel`, `Ptr`, `Var`, `Param`), with
  `contains_unbound_placeholder` covering `Tuple` / `Map` / `StructApp`.
- Inferred generic calls (`id(42)`) bind `Param(i)` from argument types;
  unbound parameters report `GenericArgInferenceFailed`, conflicting
  bindings report a `TypeMismatch`-shaped `VarConflict` (D3).
- Explicit generic calls (`id[int](42)`) get the instantiated *function*
  type `int -> int` on `TypedExprGenericArgsHir` and check arguments
  against substituted parameter types.
- Resolver D7 relaxed for direct call callees and `base[...]` bases only;
  a bare generic name in any other value position still fails with
  `GenericFunctionValueNeedsArgs`.
- `TypedExprHir::Call.type_args` records the concrete type-argument tuple
  on every generic call; the callee's `Type::Func` is rewritten to
  concrete types so no `Var` / `Param` leaks into TypedHir at call sites
  (declaration-side `Param` stays until G-T11's monomorphization pass).

#### G-T07/G-T08 review fold
- Explicit `[...]` arity errors return `Err` from `typeck_generic_args` and
  are checked again before substitution in `typeck_call`, so no `Param` /
  `Unsupported` leaks into TypedHir on the error path
  (`gt07_explicit_type_arg_arity_mismatch_is_the_only_error`).
- A local binding shadowing a generic function name keeps its own type:
  resolver D7 matches the declaration span, and typeck skips the scheme
  rewrite (`gt08_local_binding_shadows_generic_scheme`).
- Inferred calls bind `Param(i)` through `ref T` parameters like
  `unify_arg_ref_aware` (`gt08_infers_type_param_from_ref_arg`).
- `build_enum_app` / `build_struct_app` share `check_type_app_arity`;
  `build_struct_app` reuses `check_payload_storable`; `FuncScheme::instantiate`
  is the single substitution path for call and value forms.

#### G-T09: parameterized struct literals + `is_copy`
- `Pair[int, string] { first: 42, second: "age" }` parses via an optional
  `[...]` type list on `ExprStructLit`; `ast::ExprStructLit` and
  `ExprHir::StructLit` carry `type_args` (monomorphic `Display` bytes
  unchanged). `SYNTAX.ebnf` `struct_literal` updated.
- `typeck_struct_lit` checks `[...]` arity (bare `Pair { … }` →
  `TypeConstructorNeedsArgs`, too many → `ArityMismatch`), substitutes the
  arguments into field skeletons, re-runs the D6 storable seal, and records
  `Type::StructApp`; `typeck_field` reads `StructApp` fields through the
  same substitution.
- `StructApp` Copy/owned verdict is argument-dependent (`Pair[int, bool]`
  copies, `Pair[string, int]` needs `move`), with unit tests and
  `tests/e2e/valid/generic_struct_lit.fln` plus three invalid fixtures.

#### G-T09 review fold
- `typeck_assign_field` accepts `Type::StructApp` with substituted field
  types, so `p.first = 43` works and `p.first = "hi"` reports
  `AssignTypeMismatch` (`gt09_struct_app_field_write_uses_substituted_type`).
- `typeck_struct_lit` shares `build_struct_app` for arity, conversion,
  storable seals and `StructInfo` construction.

#### G-T10 / G-T11: monomorphization + per-instance ownership (D5/D6/D8)
- New `typeck/mono.rs` pass between typeck and ownership / lower: a
  deterministic FIFO worklist keyed by `(scheme, canonical concrete type-arg
  tuple)` emits one concrete `Func` per instance (`id<int>`, `id<string>`),
  rewrites every call / value reference to its mangled name and removes the
  generic scheme templates. Recursive instantiations of the same key reuse
  one instance; unbounded growth reports `MonomorphizationLimit` at the D8
  caps (256 per scheme, 1024 per module).
- `TypedFuncDeclHir` carries `type_params` so the pass knows every scheme;
  `assert_no_placeholders` enforces the D5 hard invariant that no
  `Type::Param` / `Type::Var` survives into ownership, lower, codegen, verify
  or VM (declaration-site skeletons excepted).
- G-T10 seam: typeck skips `is_copy` / `is_owned` queries on `Param`-carrying
  types; `ownership::check_instantiated_owned_args` re-evaluates consuming
  positions on each concrete instance, and `check_ownership` asserts no
  placeholders before any verdict. `id(42)` needs no `move`, `id(move s)`
  is required for `T = string`, and `y = x` inside a generic body is
  judged per instance.
- `contains_unbound_var` separates unresolved schematic `Var` (a typeck
  error) from the enclosing scheme's `Param` (legitimate in nested generic
  calls, substituted during monomorphization).
- Unit tests plus `tests/e2e/valid/generic_mono.fln` and
  `tests/e2e/invalid/generic_monomorphization_limit.fln`.

#### G-T10 / G-T11 review fold
- Removed non-test `.expect(...)` in `mono.rs` (SPEC §11/§12) with a total
  fallback for malformed `GenericArgs`.
- D8 per-module cap now counts total emitted instances, not pending worklist
  length, with `MonomorphizationLimitScope` and one diagnostic per cap scope;
  verified by `gt11_per_module_cap_reports_monomorphization_limit` on a
  1050-instance program.
- Deferred per-instance ownership verdicts to channel sends and map-value
  tuple Copy checks (`gt10_channel_send_owned_arg_requires_move_for_string_instance`,
  `gt10_map_value_tuple_copy_verdict_is_per_instance`); `call_args` now reads
  concrete `user_param_types` so builtin and `ref` arguments are not
  misclassified as consuming.
- Named `GenericRef`, `canonical_args`, `Monomorphizer`, `NoPlaceholders` and
  threaded `Span` through `Visit::ty`.

#### G-T12: lower resolves mangled instance `FuncId`s
- No lower code changes: G-T11's concrete `TypedFuncDeclHir` instances are
  registered in `LowerCtx::func_ids` by `LowerCtx::new`, so `LoadFunc`, direct
  `Call`, `lower_partial_call`, and `lower_global_init` all resolve mangled
  names (`id<int>`, `id<string>`) through the existing table with no new MIR
  instructions.
- Verified by
  `gt12_monomorphized_func_ids_resolve_load_func_call_and_global_init` and
  `tests/e2e/valid/generic_lower.fln` (`const V = id[int](42); const F =
  id[int];` plus local `g = id[string]`).

#### G-T13: zero-change bytecode / verify / VM gate
- `fleen-vm` and `fleen-verify` are untouched since 0.1.0; codegen only
  maps `Type::StructApp` to the existing `FieldTypeTag::Struct`.
- Pinned version constants (`MODULE_VERSION` 8, `MODULE_VERSION_V10` 10),
  opcode numbering, `V*_OPCODE_BASE`, the 8 v10-trigger opcodes and the
  exact MIR trigger set in
  `gt13_version_constants_opcodes_tags_and_v10_triggers_are_unchanged`.
- `gt13_no_placeholders_reach_field_type_tag_of_on_monomorphized_module`
  checks no `Param` / `Var` reaches any consumed `FieldTypeTag::of` call on a
  monomorphized module (declaration-site skeletons and schematic builtins
  exempt); generics-free byte identity remains pinned by
  `fleen-vm/tests/std_byte_identity.rs`.

#### G-T14: invalid fixture matrix
- Added 11 invalid fixtures with pinned diagnostics: 3 parser
  (`generic_call_angle` with `.err`, `generic_func_empty_params`,
  `generic_call_empty`), 3 resolver (`generic_dup_param`,
  `generic_bare_value`, `generic_curried_mismatch`), 5 typeck
  (`generic_arg_arity`, `generic_infer_failed`, `generic_arg_conflict`,
  `generic_bare_struct`, `generic_partial_explicit`), plus the existing
  e2e `generic_monomorphization_limit`.
- Generalized `TypeConstructorNeedsArgs`'s help text to "parameterized type"
  for both enums and structs (reverted in the G-T12–G-T16 review fold below
  to keep 0.0.7 enum diagnostics byte-identical to 0.1.0).

#### G-T15: valid e2e fixtures with `.expected` pins
- Added `generic_demo.fln`, `generic_option.fln`, `generic_pair.fln`,
  `generic_recursive_call.fln`, and `generic_content_version.fln` (with
  `gt15_generics_only_module_stays_at_content_driven_version` asserting v8).
- `generic_curried.fln` (curried generic declaration + partial application)
  is not landed: settled D9's `SignatureTypeParamMismatch` limits curried
  body lines to zero type parameters in 0.1.1 (pinned in G-T14); reopening
  D9 requires a new PLAN decision entry.

#### G-T16: regression net
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` and
  `cargo test --workspace` (1853 passed, 0 failed) are green.
- No 0.1.0 `.expected` output changed; 0.0.7 `enum_param_*` diagnostics and
  `*enum*` e2e outputs match their pins.

#### G-T12 – G-T16 review fold
- Added PLAN decision **D13** deferring curried generic declarations and
  `PartialApply` on mangled instances past 0.1.1 (superseding D9's §2.3
  example and §6 `generic_curried.fln` row without editing them), with
  probes for `id<T> : T -> T`, `m.id[int]`, and partial calls.
- Landed the remaining PLAN §6 valid fixtures (11 parser/resolver/typeck/e2e
  fixtures) and corrected the G-T14 count (11 new + 1 pre-existing).
- Reverted the `TypeConstructorNeedsArgs` help-text change so 0.0.7 enum
  diagnostics stay byte-identical to 0.1.0.
- Strengthened the G-T13 D5 test to assert both concrete `Holder` and
  declaration-site `Pair<A, B>` skeleton tags, and recorded the 0.1.0
  provenance of `fleen-vm/tests/std_byte_identity.rs:47`.
- Quoted actual printed messages in the TICKETS as-built records (LESSON
  L14/L15) and deduplicated the G-T12 lower test's source via
  `tests/e2e/valid/generic_lower.fln`.

#### E-T05: `docs/SYNTAX.ebnf` v0.1.1
- Bumped the grammar header to `v0.1.1` and noted the 0.1.0 additions already
  in the body; confirmed `func_decl` / `struct_decl` / `curried_sig` /
  `generic_args` / `struct_literal` against `SPEC.md §14` and every PLAN §2.2
  example (probe `/tmp/et05_plan_examples.fln` parses, resolves, typecks and
  lowers to codegen).

#### E-T06: `lang_docs/0.1.1/{en,zh}/` + release-in-progress header
- Opened this `[0.1.1]` section with the generics summary, zero-opcode /
  content-driven v10 note, "0.1.x is not a semver stability promise; 1.0.0
  is", and an explicit empty breaking set.
- Added `lang_docs/0.1.1/{en,zh}/README.md` indexes and
  `17-generics.md` covering `<...>` declarations, `[...]` calls, inference,
  explicit arity, `StructApp` literals, per-instance ownership, monomorphization
  and D8 caps, zero bytecode change, and D13's curried-generics deferral.
  The README example was probed via `/tmp/et06_readme.fln` (`42`, `hi`, `9`,
  `42`, `age`).
- Workspace version bumps (`Cargo.toml`, `std/VERSION`) remain gated on
  R-T01's tag-first release sequence.

#### R-T01 / R-T02 (local prep): website generics highlighting + smoke audit
- `website/scripts/fleen-grammar.js` highlights `<T, U>` declaration heads
  and `[Type, ...]` type arguments while keeping `arr[i]` indexing; `POST_011`
  drops `Generics`, `website/scripts/build-docs.js` is version-aware for
  chapter 17, and `npm test` (97/97) + `npm run build` (499 pages) pass.
- `scripts/smoke-six-targets.sh` exports `QEMU_LD_PREFIX=/usr/aarch64-linux-gnu`
  for `aarch64-*-gnu` (probed with `qemu-aarch64-static`); the x86_64-windows
  `.ps1 -Encoding` CI failure is recorded as non-blocking pending a Windows
  runner. `validate-meta.sh` passes; `check-versions.sh` and three
  `npm run test-static` checks await R-T01's tag-first release bump.

#### E-T05 / E-T06 / Board R review fold
- Shared the `<...>` / `[...]` regex fragments in `fleen-grammar.js`, added
  D1 trailing commas and tuple/nested type arguments
  (`show[(int, string)]`, `Pair[int, string,]`), and pinned them in
  `website/tests/fleen-grammar.mjs`.
- Corrected stale comments/test titles (`roadmap.js`, `roadmap.mjs`,
  `build-docs.js`) and the `docs/SYNTAX.ebnf` 0.1.0 block pointer (84 → 87);
  roadmap prose now states Generics implementation is complete pending the
  0.1.1 release rather than claiming it shipped.

#### Full 0.1.1 pre-push review fold
- Closed D2's named-type explicit arguments (`id[Point](p)`, `id[Opt[int]]`,
  bare `id[Point]`) with parser backtracking and resolver `GenericArgs` /
  `Index` disambiguation; `arr[i]` / `arr[i + 1]` / `obj.field[i]` stay
  indexing. Probe `/tmp/gt12probe/named_arg.fln` → `2 / 3 / 7 / 9 / 7`.
- Closed D10's qualified explicit arguments (`jsonlite.util.id[int](42)`),
  pinned by `dependency_pub_generic_scheme_explicit_type_args`.
- Synced `SPEC.md`, `docs/DESIGN.md`, `docs/SYNTAX.ebnf`, `docs/0.1.1/PLAN.md`
  (D5 wording), and stale in-code comments; documented the single
  `close_drain.expected` refresh in the `[0.1.1]` header.
- Gate: fmt, clippy, rustdoc, 1855 tests, 15/15 e2e, and empty
  `fleen-vm` / `fleen-verify` diff since 0.1.0.
- **Release published** (2026-12-26): the `v0.1.1` tag and the six target
  archives are cut (`release/0.1.1/` mirrors the 0.1.0 layout: archives +
  `meta.json` + `RELEASE_NOTES.md`).

## [0.1.0] - 2026-12-26 (Capstone Crane 🏗️ · feature-completion release)

> **Version semantics**: 0.1.0 is **not** a semver stability promise — 1.0.0
> is. 0.1.0 closes every historical "deferred to 0.1.0" item that needs **no
> abstraction machinery**; the items that need generics / traits / closures
> move to **0.1.1** (see `docs/0.1.0/PLAN.md §0.1` / `§0.2`).
>
> 0.1.0 is the **feature-completion release** — the last feature release
> before the abstraction machinery. Four boards: **tuples**, **map mutable
> write + iteration**, **string escape + intrinsic completion**, and
> **channel `close` + `select`**. Bytecode **v10** by the **generalized**
> content-driven rule. Boards A–D are implemented and green; docs synced
> (`docs/0.1.0/PLAN.md` D1–D36, `docs/0.1.0/TICKETS.md` 59 cards,
> `lang_docs/0.1.0/{en,zh}/`). Version 0.1.0 bumped across all five places
> (`Cargo.toml` / `std/VERSION` / `CHANGELOG.md` / `release/` / `lang_docs/`).

### Implemented

#### Board A: Tuples (D1–D12)
- Tuple literal `(e₁, …, eₙ)` with `n ≥ 2`; `(e)` stays grouping (there is no
  one-tuple); `()` = `unit` alias (D1/D3).
- Tuple type `(T₁, …, Tₙ)`; the 0.0.8 legacy function type `(int, int) -> int`
  is disambiguated syntactically by the presence of `->` (D2).
- Positional field access `t.i`; out-of-range → `TupleIndexOutOfRange` (D4).
- `is_copy` = conjunction of elements (D5); field read copies / deep-copies
  (D6); `==` and `as string` rejected (D7/D8); tuple as map key rejected
  and as value accepted iff all-Copy (D9).
- Tuple patterns in `choose` (D10) and the destructuring binding
  `(a, b) = expr;` (D11); no mixed new/existing destructuring (D12).
- Tuple exhaustiveness: a tuple scrutinee is all-or-nothing per element with
  no cross-arm composition (D10 as built), while a tuple pattern **inside**
  an enum payload position splits like the equivalent payload product and so
  composes with the 0.0.9 joint-coverage rule (A-T15).
- Bytecode: `TupleNew` 0xA7 / `TupleGet` 0xA8 / `TupleIs` 0xA9 /
  `TuplePayload` 0xAA; `FieldTypeTag::Tuple = 14`.

#### Board B: map mutable write + iteration (D13–D17)
- `m[k] = v` in-place **upsert**; the target must be a **place** (D13/D14);
  the write produces no value (D15); the value-slot ownership rule extends to
  the write (D16).
- `std.map.entries(m) -> [(K, V)]` — the ninth `std.map` intrinsic — so
  `for (k, v) in std.map.entries(m)` walks a map in insertion order (D17).
  `for x in m` stays 0.1.1 (needs the `for`-over-user-type protocol).
- Bytecode: `MapSet` 0xA6 / `MapSetGlobal` 0xAB.

#### Board C: string escapes + intrinsics (D18–D25)
- Four new scalar escapes `\0` `\b` `\f` `\uXXXX` (exactly four hex digits,
  no surrogates) — **breaking**: these previously lexed as `InvalidEscape`
  (D18/D19).
- `\xHH` is **dropped** (not planned): a byte escape cannot coexist with the
  scalar-unit invariant that `std.str.len` already maintains (D20).
- `std.str.substring(s, start, end)` (end-exclusive, `Result`),
  `std.str.slice(s, start, len)` (`Result`), `std.str.chars(s) -> [string]`
  (per-scalar; the escape hatch for the 0.1.1 `for`-over-`string` decision)
  — all zero-opcode VM intrinsics (D21–D25).

#### Board D: channel `close` + `select` (D26–D32)
- `std.concurrent.close(ch)` — idempotent; after close, `send` →
  `SendOnClosedChannel`; `recv` drains residuals then returns **`unit`** as
  EOF (the alternative — `recv` returning `Result` — would break every call
  site). `close` is a module-path builtin, **not** a keyword (D26–D28).
- `select { when ch1 { … } when ch2 { … } otherwise { … } }` — `select` a
  **reserved word** (**breaking**); an expression returning the ready arm's
  `int` tag (`-1` for `otherwise`); suspends when no arm is ready and no
  `otherwise` (D29–D32). `ChannelDeadlock` extends (D32).
- Bytecode: `ChanClose` 0xCF / `Select` 0xD0.

#### Bytecode v10
- Eight new opcodes (`MapSet` 0xA6, `MapSetGlobal` 0xAB, `TupleNew` 0xA7,
  `TupleGet` 0xA8, `TupleIs` 0xA9, `TuplePayload` 0xAA, `ChanClose` 0xCF,
  `Select` 0xD0), `FieldTypeTag::Tuple = 14`, **no new table** — the v1–v9
  layout stays byte-identical.
- **Generalized content-driven rule**: a module is v10 iff its MIR contains
  at least one opcode of the v10 set (`MapSet` / `MapSetGlobal` / `TupleNew`
  / `TupleGet` / `TupleIs` / `TuplePayload` / `ChanClose` / `Select`); every
  other module stays at its 0.0.11 version and is byte-identical.
- Verify: the `0xA6–0xAB` block sits inside the v2 opcode range, so the
  version check needs an explicit set-membership test (not a range
  comparison).

#### Breaking changes
- **`select` becomes a reserved word** — a program naming a binding / type /
  function `select` must rename.
- **`\0` `\b` `\f` `\uXXXX` become valid escapes** — previously
  `InvalidEscape`; the only source-visible change.

## [0.0.11] - T01-T08 implemented (Cartographer Ant 🗺️)

> T01-T08 implemented and green: `map` type + literals + `std.map` intrinsics
> + bytecode v9. Version bumped to 0.0.11 (`Cargo.toml` / `std/VERSION`);
> release publication pending (tag + archives). Codename: Cartographer Ant 🗺️.

### Implemented
- **The `map` type + `std.map` intrinsics** (PLAN D1–D8): `map { k -> v, k2 -> v2 }`
  literals; `m[k]` access riding the existing `index_suffix` (zero parser change, D4)
  returning `Result[V, string]` (D3); `std/map.fln` with eight intrinsics (`get` /
  `insert` / `remove` / `contains` / `keys` / `values` / `len` / `clone`, D3 — the
  0.0.9 `std.str` batch template, zero opcodes); always-owned `map[K, V]` (D2); key
  whitelist `{int, bool, string}` (D5, `MapKeyNotComparable`); no `Future` / `channel`
  / `ptr` in the `V` slot (D6); insertion order preserved via `HashMap` + order `Vec`
  + a `KeyHash` wrapper (D8).
- **Bytecode v9** by the content-driven rule (D7): a module is v9 only when a `NewMap`
  (0xAF) was encoded; every map-free module (including every `std` module) stays v8.
  One new opcode (`NewMap` 0xAF), one new `FieldTypeTag` variant (`Map = 13`), no
  other table or opcode change — `docs/BYTECODE.md` gains a v9 note only.

### Review follow-up (same release)
- **D7 restored in code**: every map-free module (including every `std`
  module) emits v8 again — the version byte is content-driven over a MIR
  scan for `NewMap`, not a blanket bump.
- **`.flnc` field-tag 13 decoded**: `decode_field_tag` recognizes
  `FieldTypeTag::Map`, so a struct/array holding a map round-trips through
  the project format.
- **Duplicate literal keys overwrite in place** (`NewMap`): `map { 1 -> "a",
  1 -> "b" }` has one entry (the same posture as `std.map.insert`, D8).
- **Consuming `insert`/`remove` (D2)**: a bare owned map argument to
  `std.map.insert` / `std.map.remove` is upgraded to a move in the
  ownership pass — reuse is the ordinary `UseAfterMove`; `clone` keeps the
  original alive (the PLAN D2 canonical spelling).
- **Chained `m[k][k2]` (D4)**: the index suffix peeks the `Ok` payload of
  the previous read, typeck-side (`chain_base`) and VM-side (`ArrGet`).
- **`ArrGet` map arm hardened** with the deep-fork backstop (forged
  bytecode only).
- **New tests**: the verify v9 gate (ascending version matrix), VM map
  runtime arms (duplicate key, chained lookup, insert/remove round-trips),
  typeck ownership/chain tests, and 6 new `map_*` e2e invalid fixtures.

### Breaking
- ⚠️ **`map` becomes a reserved word** (D1) — the 0.0.11 declared breaking set. A
  user identifier named `map` (variable / function / struct / enum) will no longer
  be legal.

## [0.0.10] - 2026-11-25

> Drafted by T06 (docs sync); finalized at the T08 release gate. No bytecode
> change (D7): the version stays v8, no new opcodes, no table changes.

`Result` declared in std + string interpolation (PLAN D1–D7; codename
**Loom Spider 🕸️**). The only source
breaking set: a **string literal containing the exact sequence `${`** (previously
a literal `$` followed by `{`) — the `${` sequence in an existing string is now
interpolation. No bytecode change (D7): the version stays **v8**, no new opcodes,
no table changes — `docs/BYTECODE.md` is untouched.

### Added
- **String interpolation `"${expr}"`** (D4–D6, T04–T06): `${expr}` embeds a full
  expression (recursive — nested interpolating strings work); `int` / `float` /
  `bool` stringify via exactly the `as string` path (`ToStr`), `string` embeds
  verbatim (deep-copied, never moved), any other type is `InterpUnsupportedType`;
  no format specifiers. Lowering desugars to a `std.str.concat` chain, so a
  literal **without** `${` compiles **byte-identically** to 0.0.9. New lexer
  errors `UnclosedInterpolation` (EOF inside `${…}`) and `InvalidEscape`.
- **`\$` escape** (D4): the one new escape, producing a literal `$`. Without it,
  `$` is special only immediately before `{`, so `"cost: $5"` is unchanged.
- **`import std.result`** (D1, T01–T03): the `Result` module is now a normal
  declared module. `Ok` / `Err` / `Result` remain available in every file
  without an import (see Changed).

### Changed
- ⚠️ **`${` in a string literal now begins an interpolation** (D4) — the
  milestone's breaking set. A source string containing the exact sequence `${`
  is lexed as an interpolation; escape the dollar as `\${` to keep the literal
  text.
- **`Result` is declared in std, not a compiler builtin** (D1): `std/result.fln`
  declares `pub enum Result<T, E> { Ok(T), Err(E) }` as the language-level source
  of truth, and the compiler maps `std.result.Result` onto the internal `Result`
  type. **Language-level only** — the backend (the `Result` opcodes 0xA0–0xA4,
  `FieldTypeTag::Result = 6`, the VM `Value::Ok` / `Value::Err`) is untouched, and
  no `enum_defs` entry is emitted (the module is declaration-only).
- **`Ok` / `Err` / `Result` are now non-shadowable** (D2): available in every file
  without an import, but naming a binding/parameter/func/struct/enum `Ok`, `Err`,
  or `Result` is a `ReservedBuiltinName` error — a behavior change from ≤0.0.9,
  where they could be overwritten Python-style (see `docs/0.0.10/PLAN.md` D2).
- `?` propagation and choose-on-Result keep their exact 0.0.2 / 0.0.9 semantics
  and lowering (D3).

### Fixed
- *(none in 0.0.10 — no regressions found)*

## [0.0.9] - 2026-11-21

Small repairs (PLAN D1–D7; codename **Mending Weaverbird 🪡**). Breaking set:
`break` / `continue` become reserved words. No bytecode change (D6): the
version stays v8, no new opcodes, no table changes.

### Added
- **Zero-payload variant patterns are variant references** (BUG-2 fix, D1):
  inside a pattern a bare identifier naming a zero-payload variant no longer
  occupies the binding namespace — `when P(None, None)` compiles and matches
  (repeated **binding** names still `DuplicateBinding`; lookup order:
  same-pattern earlier bindings → enclosing locals → zero-payload variant →
  unresolved). Exhaustiveness gains a strictly-additive second disjunct (D7):
  guard-free arms covering one variant **jointly** are accepted via
  constructor splitting over the coverage matrix — every program exhaustive
  under 0.0.7 stays exhaustive, and cross-position coverage holes are still
  rejected (`P(Some, None)` + `P(None, Some)` is not exhaustive).
- **Result-`choose` accepts `otherwise` / general arms** (D2): the 0.0.2-era
  `UnsupportedFeature "… deferred to U07"` branch is deleted — `otherwise`
  occupies the attempt-chain tail slot, or-pattern arms route per
  alternative, and `ChooseResultNeedsOkErrArms` is retired (the
  exhaustiveness gate is typeck's `ChooseNotExhaustive`, as for every other
  scrutinee type). Guard arms are documented (they lower via 0.0.7's attempt
  chain; a guarded arm still needs an unguarded duplicate or an `otherwise`).
- **`break` / `continue`** (D4): reserved-word statements (unit-valued, not
  expressions — `x = break` is a parse error), binding to the innermost
  enclosing `while` / `for` (both skeletons). Lowered to deferred `Jump`s to
  the loop exit / continue edges; `for` splits out the index-advance block
  only when the body records a `continue` (content-driven layout —
  `continue`-free bodies stay byte-identical). `BreakOutsideLoop` /
  `ContinueOutsideLoop` reject top level, loop-free bodies, `choose` arm
  bodies, and every function/`async` boundary (lexical containment). No
  labeled break, no `break <value>` (D4).
- **std.str intrinsic batch** (D3, eight VM intrinsics — zero opcodes):
  `parse_int` / `parse_float` (`Result`-valued parsers; overflow and
  non-numeric input are `Err` values), `trim`, `contains`, `starts_with`,
  `ends_with`, `index_of` (`Result`; not-found is `Err`, indices count
  Unicode scalar values), `replace` (an empty pattern is a no-op — not
  Rust's boundary insertion). Documented in `std/str.fln`.

### Changed
- ⚠️ **Breaking**: `break` and `continue` are reserved words — programs
  using them as identifiers must rename (the only source breaking set;
  the 0.0.5/0.0.6 precedent).
- Every compiled module's leading builtin table carries the eight new
  builtin names, so module streams grow (~+323 bytes on the pinned probes)
  and the two 0.0.8 flag-off/std byte-identity pins became self-pins —
  re-captured from this milestone's own output, because the stream grows by
  design now and cross-version byte identity no longer holds (T05 as-built).
  The content-driven version rule is unchanged: no new opcode reaches the
  stream, so touched modules stay v7 unless a `PartialApply` is encoded.

### Fixed
- BUG-2 (`docs/0.0.7/BUGS.md`): `when P(None, None)` no longer a
  `DuplicateBinding` resolve error (see Added).
- **Result-`choose` dispatch spill** (found by the T07 example sweep): two
  general-path Result `choose`s (`otherwise`, guards, nested payloads) in
  **one** function body failed bytecode verification with
  `StackDepthMismatch` — the second choose's `IsErr` conditional is emitted
  into the first choose's merge block, which is not physically last (the
  first choose's fallback body and err entry follow it in creation order),
  so the untaken (Ok) edge fell through into the earlier fallback body
  instead of the second choose's ok entry. The dispatch now calls
  `spill_for_fallthrough` first (a depth-preserving `Jump`; a no-op for the
  common single-choose shape, so every choose in one body verifies).
  Latent since 0.0.7's attempt-chain generalization; surfaced by the 0.0.9
  `otherwise` completion making the unguarded shape common. Regression
  fixtures: `tests/e2e/valid/result_choose_otherwise_twice.fln`, the
  `t07_second_result_choose_ok_entry_is_physically_next` lower test, and the
  `t07_two_result_otherwise_chooses_in_one_body_verifies` verify test.
- Docs debt recorded at planning time (T06): BUG-1 and the captured-builtin
  gap were already fixed **inside the `v0.0.8` tag** (`a5b8bd7` /
  `8dbbc8b`); the stale "known limitation" wording in this CHANGELOG,
  SPEC.md, `docs/0.0.8/TICKETS.md`, and the 0.0.8 examples is corrected.

## [0.0.8] - 2026-11-18

Codename: **Cheeky Hamster 🐹** (per `docs/0.0.8/PLAN.md`). Non-breaking additive (D16).

### Added
- **Per-file feature flags** (D1): a new `#feature` magic statement —
  `#feature curry` — accepted only in the file header region (before the
  first item; comments and blank lines do not end the region). Directive
  lines take no semicolon and are newline-terminated. The parser records a
  per-file feature set (`FileId → FeatureSet`), consulted by parser, typeck
  and lower; unknown features are a hard error (`UnknownFeature`),
  duplicates are `DuplicateFeature`, a directive after the first item is
  `FeatureDirectiveMisplaced`. The directive is unconditional grammar — it
  is recognized in every file, flag-on or flag-off (it *is* the flag
  carrier). `curry` is the only registered feature name in 0.0.8.
- **Two-part curried declarations** (D2/D3, strict per file): in a
  `curry` file a function is declared as a signature line plus a body —
  `add: int -> int -> int` / `add(a, b) = a + b` (block or `= expr` body;
  the signature is single-line by grammar). The signature carries the
  modifiers (`async`/`unsafe`/`trusted`) and `pub`; the body line takes
  none (`PubOnCurriedBody` / `ModifierOnCurriedBody`), duplicate body
  parameters are `DuplicateParam`. The legacy `func` form is a parse error
  in a flag-on file (`FuncFormForbiddenInCurryFile`); in flag-off files
  the two-part productions do not exist. The resolver matches bodies to
  signatures by name, order-enforced (`BodyWithoutSignature`,
  `SignatureWithoutBody`, `SignatureArityMismatch`), registers signatures
  before bodies resolve (recursion and forward reference unchanged), and
  synthesizes a matched pair into an ordinary function — typeck, lower,
  codegen and the project-mode entry wiring see an ordinary `main`/`func`.
  Cross-module: the export/import tables carry the signature exactly as
  `func` exports do; the importing file's flag never affects what it sees
  (D6).
- **Curried arrow function types** (D4, flag-on files): `arrow_type` —
  right-associative `int -> int -> int` (canonicalizes to
  `Type::Func([int, int], int)`), accepted in every type position;
  `() -> int` is the zero-parameter form (`unit -> int` is unary over
  `unit`), `(int -> int) -> int` groups a param-side chain (param-side
  functions never merge), and the legacy tuple spelling
  `(int, int) -> int` stays legal as sugar with the same canonical type.
  Type rendering picks the spelling per the *file's* flag — flag-off
  diagnostics keep the pre-0.0.8 text byte-identical.
- **Implicit partial application** (D5/D7/D9, flag-on call sites): a call
  to a participating callee with `k < n` arguments produces a function
  value over the remaining parameters (`add(10)` is an `int -> int`;
  `k = 0` is the degenerate partial; `k > n` stays `ArityMismatch`).
  Participation is a call-site rule — the callee's file flag is irrelevant
  (D6), so a flag-on file may partially apply flag-off imports — but the
  callee must be fixed-arity, non-variadic, without `ref`/`ptr` parameters
  and without `unsafe`/`trusted` modifiers (permanent exemption, D9).
  Fixed and schematic builtins participate (`range_from(0)` is
  `int -> Range`; a schematic partial stays ambiguous while a type
  variable is unresolved); a partial's argument ownership is the
  full-call rule set; a partial is Copy like any function value (D11) and
  does not satisfy a full-arity `Func` parameter (no coercion, D6).
  `async` callees participate uniformly — a partial is
  `(rem) -> Future<T>` (D12). An expression statement discarding a
  partial is `PartialApplicationDiscarded` (D10). Lowering: a partial
  call (direct or indirect) emits `LoadFunc` + applied arguments +
  `PartialApply k`, skipping the inline-lowering reroute of
  `range`/`range_from`/iter helpers on partial sites (D8).
- **Bytecode v8 — `PartialApply` (0xCE)** (D13/D14): one new opcode in
  the reserved `0xCE–0xDF` group, `u8` operand; the version bump is
  **content-driven** — writers emit version 8 iff at least one
  `PartialApply` was emitted, else 7 (a flag-on file without partials
  ships a v7 module); readers accept `{1..8}`, v1–v7 decode unchanged.
  verify validates the `PartialApply` stack shape (pops `k+1`, pushes 1).
- **VM captured function values** (D11/D15): `Value::Func` carries a
  capture list (`Func { id, captures }`; bare functions unchanged);
  `PartialApply k` pops the function and `k` arguments and pushes the
  captured value; `CallValue` consumes `captures.len() + argc` and the
  total must equal the callee's parameter count. Copy paths deep-copy a
  non-empty capture list — two copies of a partial consume their own
  snapshots. The VM is unconditional and flag-blind (D15); captures are
  never serialized (D14).
- E2E: the whole matrix runs in **both modes** — every pre-0.0.8 fixture
  passes byte-identically (the non-breaking gate, D16) — plus flag-on
  fixtures (`curry_demo`, `partial_flow`) and per-mode invalid fixtures
  (`FuncFormForbiddenInCurryFile`, discarded partial, partial of an
  `unsafe` function, `UnknownFeature`, `#` mid-file, unchanged
  flag-off `ArityMismatch`); project fixtures pin cross-flag import both
  directions and the per-module v7/v8 split.
- `examples/0.0.8/` — the single-file `curry_demo.fln` (two-part
  declarations, partial application, a partial through std `map` and
  through a higher-order parameter) and the multi-module `curry_tour/`
  project (flag-on `main` partially applying flag-off `helpers` exports,
  a partial flowing into the flag-off `twice` helper) with README (T10).

### Non-breaking
- **This release is additive** (D16): every new form is behind the
  per-file `#feature curry` directive; a file without the directive
  compiles to the same bytecode as 0.0.7 (flag-off snapshots pin this),
  too-few-args calls in flag-off files keep `ArityMismatch`, and std is
  untouched — written flag-off, compiled flag-off, full-arity call sites
  only.
- **Known limitation — fixed within this release** (corrected 0.0.9 T06): a
  partial over an **inline-lowered builtin** (`range`/`range_from`/`map`/
  `filter`/`foldl`/`foldr`/`take`) originally failed at runtime with
  `UnknownBuiltin` (the recorded T08 gap, `docs/0.0.8/TICKETS.md` T09
  deviations). Commit `8dbbc8b` ("VM runtime for captured range /
  inline-iter builtins") — inside the `v0.0.8` tag — closed it: captured
  function values for the inline-lowered builtins run end to end
  (`range_from(0)` partials included). Partials over user functions ran
  end to end from the release onward.

## [0.0.7] - 2026-11-14

Codename: **Mantis Shrimp 🦐** (per `docs/0.0.7/PLAN.md`). Non-breaking additive (D10).

### Added
- **Parameterized enums** (D1): an `enum` head may declare type parameters —
  `enum Option<T> { Some(T), None }`, `enum Pair<A, B> { P(A, B) }`. The
  parameters live in a declaration-local scope and every use site must be
  **fully applied** (`Option<int>`; a bare `Option` in type position is
  `TypeConstructorNeedsArgs`, too many args is `ArityMismatch`). Both use-site
  spellings are accepted: angle (`Option<int>`) and bracket (`Pair[int, string]`,
  the builtin `Result[T, E]` form — D9). Constructor sites infer the parameters
  from the payload arguments; a zero-payload variant fixes none, so
  `Option.None` needs a context annotation (`TypeParameterAmbiguous` otherwise).
  Type parameters ride through resolve (module export/import tables carry the
  arity) and the `RecursiveEnum` ban carries forward unchanged
  (`enum List<T> { Cons(T, List<T>) }` is rejected, D3).
- **Argument-dependent `is_copy`** (D2): `is_copy(App(T1..Tn))` substitutes the
  arguments into the payload types and re-evaluates the payload-Copy rule —
  `Option<int>` is Copy, `Option<string>` is owned, `Pair[int, string]` is
  owned. Monomorphic enums keep the 0.0.6 constant rule as the arity-0 case.
- **Pattern-matching completion** (D4–D7): the pattern grammar is recursive.
  Multi-payload destructuring — `when P(a, b)` binds every payload, strictly
  (`ArityMismatchInPattern` on a count mismatch, D4). Nested patterns —
  `Ok(Some(x))`, `Some(P(a, b))`; bindings from all levels land in the arm
  scope (D5). Or-patterns — `p₁ | p₂` matches either alternative; all
  alternatives must bind the same names with the same types
  (`OrPatternBindingMismatch`), and exhaustiveness takes the union of the
  alternatives' coverage (D6). Type guards — `pattern: T` ascribes a type to
  the match; compile-time only, no runtime test (`PatternTypeMismatch` on a
  mismatch, D7). Lowering chains nested payloads with re-parked subjects and
  lowers one test chain per or-alternative into a shared body block; typeck's
  exhaustiveness is payload-aware (a literal sub-pattern never covers its whole
  payload type).
- **Bytecode v7** (D8): `enum_defs` gains one `type_param_count: u32` per enum
  (0 for a monomorphic enum), written after `variant_count`; parameter names
  are not serialized (declaration-local, no runtime meaning). Writers emit
  version 7, readers accept `{1, 2, 3, 4, 5, 6, 7}`; no new opcodes, no
  `FieldTypeTag` change, `Value::Enum` unchanged — the VM needs no source
  changes (the run gate widened to `1..=7`).
- E2E fixtures: valid `option_demo` / `pair_demo` / `nested_pattern` /
  `or_pattern` / `type_guard`; invalid `option_needs_args` / `option_arity` /
  `recursive_param_enum` / `or_pattern_binding_mismatch` / `type_guard_mismatch`.
- `examples/0.0.7/` — the single-file `option_demo.fln` (T09) and the
  multi-module `tour/` project (parameterized enums, nested / or / guarded
  patterns) with `tests/enum_param_case.{fln,expected}` (T10).

### Non-breaking
- **This release is additive** (D10) — a first for the 0.0.x line. The only
  source-visible changes are new syntax (enum type parameters, the extended
  pattern grammar); no existing program changes meaning, and `is_copy` only
  becomes argument-dependent for enums that have parameters (none exist before
  0.0.7). No deprecation aliases, no opt-out flags.
- **`Result[T, E]` stays builtin** (D9): the `Result` → std enum migration is
  deferred to 0.1.0; 0.0.7 carries the two parameterized spellings (builtin
  bracket `Result[T, E]`, user-defined angle `Option<T>` — both accepted for
  user enums too) as recorded 0.0.x debt.

## [0.0.6] - 2026-11-08

### Added
- Tagged unions: `enum` declarations with ordered variants and typed payloads
  (zero- and multi-payload), variant constructors (`Color.Red`, the dotted form
  `EnumName.Variant`), and generalized `choose` exhaustiveness (the `Result` rule
  applied to enums — one arm per variant, or an `otherwise` arm). 0.0.6 patterns
  bind the **first payload only**; a multi-payload variant can be constructed but
  not fully destructured.
- `enum` is a reserved word (the 0.0.6 breaking change, D6).
- Type rules (D1/D2): `is_copy(E)` = all payloads of all variants are Copy (the
  same rule as a struct); owned enums are consumed by `choose` (`choose move s`).
  Recursive enums (directly or through an array/payload) are rejected at typeck
  (`RecursiveEnum`). Enums are not comparable (`==` is a type error) and the
  0.0.2 `as string` cast whitelist does not include them.
- Bytecode v6 (writers emit version 6, readers accept `{1, 2, 3, 4, 5, 6}`): the
  enum instructions `EnumNew` (0xCB, u16 enum id + u16 variant id, `p1 … pn → e`),
  `EnumIs` (0xCC, u16 variant ref, `e → bool`), `EnumPayload` (0xCD, u16 variant
  ref + u16 payload index, `e → p`); the `Value::Enum { variant, payload }`
  runtime value (not serialized); the appended `enum_defs` table (after
  `struct_defs`) and `FieldTypeTag::Enum = 12` (D4). `enum_defs` is written only
  for `version >= 6`, so the v1–v5 layout is byte-identical.
- Verify cross-checks `EnumNew` ids/payload arity (`EnumIndexOutOfRange`), gates
  the v6 opcodes (0xCB–0xCD) out of v1–v5 modules, and tracks their stack effects;
  the VM re-checks ids at runtime (`EnumIndexOutOfRange` / `EnumVariantOutOfRange`
  / `EnumPayloadMismatch`).
- Array library completion (D5): `std.arr.concat` and `std.arr.flatten` intrinsics;
  `std.collection.iter.fold` renamed to `foldl` and `foldr` added (the same eager
  builtin-backed helpers as `map`/`filter`/`foldl`).
- E2E valid fixture `tests/e2e/valid/enum_demo.fln` (+ `.expected`); invalid
  fixtures `enum_choose_not_exhaustive`, `enum_recursive`, `enum_cast`, `enum_eq`
  (each `.fln` + `.stderr` + `.exit`).
- `examples/0.0.6/tour` — a multi-module project (enums, pattern matching, and
  `concat`/`flatten`/`foldl`/`foldr`) with `tests/enum_case.{fln,expected}` and
  `examples/0.0.6/README.md`.
- `release/0.0.6/RELEASE_NOTES.md`.

### Changed
- Workspace and std `VERSION` bumped to `0.0.6`; bytecode version is 6 (readers
  accept `{1, 2, 3, 4, 5, 6}`).
- Synced `docs/DESIGN.md` (composite-types enum entry + §9.8, §17 matrix and 0.0.6
  goal, §18 roadmap), `docs/BYTECODE.md` (v0.0.6 header, §2/§3.2 enum types, §4.2
  0xCB–0xCD, §5.17, §6.11, §8 verify + stack depths, §9 `enum_defs`/version 6, §10
  version table), `docs/SYNTAX.ebnf` (v0.0.6, `enum_decl`/`enum_variant`/
  `enum_pattern`), `SPEC.md` / `AGENTS.md` / `CLAUDE.md` (0.0.6 goal, §14 enum
  block, §15 matrix + 0.0.6 status), and `docs/0.0.6/TICKETS.md` (T08 complete).

### Breaking
- `enum` is a reserved word (D6) — an identifier named `enum` is now a parse error.
- `std.collection.iter.fold` is renamed to `foldl` and `foldr` is added (D5).

# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/),
and version semantics follow [SPEC.md](SPEC.md) §13 (`0.0.x` = early development, unstable API).

## 0.0.5 — Careful Hedgehog (2026-11-02) 🦔

The release that makes raw pointers explicit and matures the toolchain: `unsafe` / `trusted`
function modifiers gate a new raw-pointer layer (`ptr<T>` / `addr` / `deref_ptr`), pointers
never cross the async world, and the toolchain gets a standardized CLI, a six-target
release pipeline, and a version-pinned std distribution. Planning and design decisions:
[docs/0.0.5/PLAN.md](docs/0.0.5/PLAN.md) (D1–D8); implementation tickets:
[docs/0.0.5/TICKETS.md](docs/0.0.5/TICKETS.md) (T01–T10 all landed).

### Language Features

- **Raw pointers** (T01/T02/T05/T06, D1/D2): `ptr<T>` is a type in constructor position,
  **non-Copy and move-only** (`clone p` → `CloneOfPointer`) and **non-storable**
  (`PtrNotStorable` — no struct fields, array elements, box cells, or globals); `addr x`
  takes the address of a place (local, global, struct field, array element, box interior;
  immutable bases and `ref`-parameter bases are rejected); `deref_ptr p` reads/writes
  through the pointer (the settled T02 spelling — `deref` itself stays box-only). Every
  pointer use is an **unsafe operation** (D2): creating one and using one both require an
  `unsafe`/`trusted` body, because Fleen has no borrow checker and safe code could move the
  referent out from under a pointer.
- **`unsafe` / `trusted` function modifiers** (T03, D3): `unsafe func` bodies may contain
  unsafe ops and are callable only from unsafe/trusted bodies (`UnsafeCallOutsideUnsafe`);
  `trusted func` bodies may also contain them but are callable from anywhere (the author
  attests). They compose with `async` in either order (D4). The rule is lexical, mirroring
  0.0.4's `RefInAsync` — no call-graph analysis.
- **Pointer boundary rule** (T04, D4): a `ptr<T>` may not be captured across an `await`,
  moved into a task, or sent through a channel — `PtrAcrossBoundary`, the sibling of
  `RefInAsync`; `async unsafe func` / `unsafe async func` parse and gate the same way.

### Toolchain

- **Bytecode v5** (T05/T06): `AddrOf` / `LoadPtr` / `StorePtr` (0xC8–0xCA) in the reserved
  expansion band; `Value::Ptr` holds a stable-cell handle (promote-on-addr) and is **not
  serialized** — v1–v4 `.flnc` fixtures still decode, verify and execute unchanged, and a
  v5 opcode in a v1–v4 module is rejected (`V5OpcodeInV1V2V3V4Module`). `.flnc` version
  writes `5`, readers accept `{1, 2, 3, 4, 5}`. Specification: [docs/BYTECODE.md](docs/BYTECODE.md)
  §5.16
- **CLI standard** (T07, D6): `clap` (derive) for `fleen-vm`, `flint`, and `fleen-verify`;
  uniform `--project` / `-h/--help` / `-V/--version` / `--quiet` / `--no-color`; formal
  exit codes (0 success, 1 compile/resolve/verify/runtime failure, 2 usage/IO);
  rustc-style colored span diagnostics (plain ANSI, `NO_COLOR` honored)
- **Release pipeline** (T09, D7): `.github/workflows/release.yml` triggers on `v*` tags and
  builds six targets — x86_64/aarch64 Linux (musl static included), x86_64/aarch64 macOS,
  x86_64 Windows — into flat archives (four binaries + `std/` + README; `.tar.gz` for
  Linux/macOS, `.zip` for Windows); the Windows job runs an explicit `std.io.read_line`
  smoke test. No install script — README documents manual install
- **std distribution** (T08, D8): one shared std-resolution order — `FLINT_STD_PATH` →
  `$FLINT_HOME/std/<compiler-version>/` → embedded — with a strict version check (a mismatch
  is a hard error naming both versions, never a silent fallback); `flint check --std`
  reports the effective source
- **Docs/status**: T10 synced the design spec (DESIGN §10.7/§12/§17/§18), the EBNF grammar,
  the SPEC quick reference and feature table, and the README; workspace and `std/VERSION`
  bump to 0.0.5. Release publication (tag/archives) is the separate step.

### ⚠️ Breaking

- **`ptr`, `addr`, `deref_ptr`, `unsafe`, and `trusted` become reserved words**: 0.0.4
  programs using them as identifiers must rename them. Nothing else breaks — `deref`
  remains box-only (the pointer spelling is additive, so existing safe call sites are
  untouched), and every prior `.flnc` fixture still verifies and executes.
- **Known limit (documented, T03)**: an `unsafe func` called *through a function value*
  escapes the static call check (first-class functions); the VM's `LoadPtr` / `StorePtr`
  backstop is the last line of defense.

## 0.0.4 — Patient Ants (2026-10-25) 🐜

The release that lets tasks talk: cooperative `async` / `await` over `Future<T>` coroutine
frames, a single-threaded cooperative executor, and message-passing `channel<T>` — with an
ownership boundary (async is borrow-free) that keeps the 0.0.2 model intact without a borrow
checker. Planning and design decisions: [docs/0.0.4/PLAN.md](docs/0.0.4/PLAN.md)
(D1–D6); implementation tickets: [docs/0.0.4/TICKETS.md](docs/0.0.4/TICKETS.md) (T01–T10 all landed).

### Language Features

- **`async` functions + `await`** (from T02/T05): `async func f(...): T` returns `Future<T>`
  to the caller while the body still returns `T`; the future is a heap coroutine frame
  (D1 — locals + saved operand stack + resume PC) driven by the postfix operator
  `e await` (`Future<T>` → `T`), composable with `?` as `e await?`. `Future<T>` is non-Copy,
  movable, and driven once; `await` on a non-future is `AwaitNonFuture`
- **Cooperative executor** (from T06): a single-threaded round-robin scheduler in the VM.
  `std.async.run(tasks: [Future<unit>])` spawns and joins several roots (re-entrant inside
  async bodies); `std.async.yield_now()` is an explicit cooperative yield; `std.io.sleep(n)`
  is an awaitable timer (ready tasks always beat due timers, and timer wake order is
  deterministic). A top-level await in `main` boots a blocking drive, so a normal program
  "just works"
- **Channels** (from T07): `channel<T>(cap)` is a reserved-word constructor — `cap = 0` is a
  rendezvous channel (direct handoff), `cap > 0` a bounded buffer. `c.send(v)` / `c.recv()`
  suspend on full/empty; payloads travel by **ownership move** (Copy payloads copy). Channels
  are non-Copy and move-only (`clone ch` is rejected by `ChannelNotClonable`);
  `std.concurrent.split(ch)` is the **one explicit fork point** giving a second handle to the
  same buffer. There is no `close` / `select` / `for`-over-channel in 0.0.4 (deferred to
  0.1.0); a run where every remaining task is blocked on channels is a `ChannelDeadlock`
  runtime error
- **Static concurrency boundary** (from T03/T07, D2/D4/D5): an `async func` cannot take a
  `ref` parameter or move a borrow across any await/task/channel boundary (`RefInAsync`,
  `ChannelNotBorrowable`) — the entire `Send` rule is one line; async bodies may read globals
  (auto deep copy) but never write them (`AsyncGlobalWrite`); an owned variable handed to
  `send` needs an explicit `move`/`clone` (D6, `OwnedArgRequiresMove` with a channel branch)

### Toolchain

- **Bytecode v4** (T05/T07): async/channel instructions in the reserved 0xC0+ region —
  `AsyncStart` / `Suspend` / `Poll` / `Await` (0xC0–0xC3) and `ChannelNew` / `ChannelSend` /
  `ChannelRecv` / `ChannelSplit` (0xC4–0xC7); `Value::Future` / `Value::Channel` join the
  value model as **non-serialized** runtime variants; `.flnc` version writes `4`, readers
  accept `{1, 2, 3, 4}` with **zero layout changes** (no new table) — v1/v2/v3 `.flnc`
  fixtures still decode, verify and execute unchanged, and a v4 opcode in a v1–v3 module is
  rejected (`BadOpcode`). Specification: [docs/BYTECODE.md](docs/BYTECODE.md) §5.15
- **std additions**: `std.async` (`run` / `yield_now`) and `std.concurrent` (`split`) —
  compiler/VM primitives documented in `std/async.fln` / `std/concurrent.fln`;
  `std.io.sleep` joins `std.io`
- **Verify** gains the Δdepth table for the eight new instructions and the v4 opcode gate
- **Project demo**: `examples/0.0.4/tour` — a flint project exercising async fn, await,
  the executor, and both channel shapes end to end

### ⚠️ Breaking

- **`async`, `await`, and `channel` become reserved words**: 0.0.3 programs using them as
  identifiers must rename them. Nothing else breaks — `Future` stays a plain identifier
  (only the `Future<T>` type form is new), Copy/owned semantics are unchanged, and every
  0.0.3 program compiles as-is modulo these three renames
- `.flnc` `version` is now written as `4` (0.0.3 files with `version = 3` remain readable —
  the format has no layout change)

## 0.0.3 — Busy Beaver (2026-10-18) 🦫

The release that gives values shape: aggregation types (`struct`, `[T]`), the `for` loop,
the module system, the `std` library, and the `flint` package manager. Planning and design
decisions: [docs/0.0.3/PLAN.md](docs/0.0.3/PLAN.md); implementation tickets:
[docs/0.0.3/TICKETS.md](docs/0.0.3/TICKETS.md) (V01–V10 all landed).

### Language Features

- **`struct`** (from V02): struct declarations (`pub` optional), literals (all fields must be
  initialized), field access, and field assignment (one level, on a local/global struct);
  `is_copy(S)` = all fields Copy, otherwise the struct is an owned type (`move` / `clone`);
  recursive structs are rejected (`RecursiveStruct`), and `move p.f` is rejected (`MoveOutOfStruct`)
- **`[T]` arrays** (from V03): array literals, index read/write (`a[i]`), and `len` built-in;
  arrays are owned values with `move`/`clone` semantics for every element type; indexing is
  bounds-checked at runtime (out of bounds to `IndexOutOfRange`); empty literals need a type
  annotation (`CannotInferArrayType`)
- **`for` loop + `Range`** (from V04): `for x in iterable { … }` over arrays `[T]` and ranges
  (`start..end`, end-exclusive); the loop variable is a fresh immutable binding per iteration;
  the iterable is evaluated once; `Range` is a Copy value built by `std.collection.range` /
  `range_from`
- **Modules** (from V05): `import` resolves module paths to `.fln` files, top-level `pub`
  controls cross-module visibility, qualified paths (`net.tcp.make`) reach functions, globals,
  consts and structs, `--project <dir>` compiles whole source trees while single-file
  `cargo fln file.fln` remains unchanged; `FileId`/`SourceMap` give every diagnostic a
  `file:line:column`; import cycles (`CircularImport`), missing files (`ModuleNotFound`),
  name collisions (`DuplicateModule`) and cross-crate back-edges (`CrossCrateImport`) are
  hard errors
- **`std` library** (from V06): modules `io` / `str` / `num` / `arr` / `collection` / `os` / `time`.
  `print` / `println` / `read_line` (io), `len` / `concat` / `split` and the `from_*` cast helpers (str),
  `abs` / `min` / `max` / `sqrt` / `floor` (num), `len` / `get` (→ `Result`) / `set` / `push` over
  schematic `[T]` (arr), `args` / `exit` (os), and `now_millis` (time).
  The std root ships in `std/*.fln` and is embedded into the compiler; only VM-irreducible primitives
  are intrinsics, everything else is ordinary Fleen; the prelude stays `print` only (D7)
- **std iterator helpers** (from V07): eager `map` / `filter` / `fold` / `take` in
  `std.collection.iter` (arrays in, arrays out; lazy iterators wait for generics in 0.1.0)

### Toolchain

- **`flint` package manager** (from V08): new `flint-cli` workspace crate. `flint.toml`
  declares git-only dependencies pinned by a committed `Flint.lock`; `flint new / build /
  run / check` scaffold, compile (whole-program, dependency crates + std) and execute a
  project; `flint test` runs `tests/*.fln` against `.expected`. Git access shells out to the
  `git` CLI; cache lives under `$FLINT_HOME` (default `~/.flint`); dependency sources are
  read-only and their `pub` items are importable as `<crate>.<module>`.
- **Bytecode v3** (V02–V04): struct instructions (`StructNew` / `GetField` / `SetFieldLocal` /
  `SetFieldGlobal`, 0xB0–0xB3), array instructions (`ArrNew` / `ArrLen` / `ArrGet` /
  `ArrSetLocal` / `ArrSetGlobal`, 0xB4–0xB8), Range instructions (`MakeRange` / `RangeStart` /
  `RangeEnd`, 0xB9–0xBB), the appended `struct_defs` table, and the `Value::Struct` / `Value::Arr`
  / `Value::Range` value variants (specification: [docs/BYTECODE.md](docs/BYTECODE.md))
- **Compatibility gate** (from V09): committed v1 / v2 / v3 `.flnc` fixtures are decoded,
  verified and executed on the 0.0.3 verify/VM on every `cargo test`, every example under
  `examples/` is compiled·verified·run, and the whole §8 test matrix is green
- **Fixed**: constant-pool interning is now truly bit-exact — `Const`'s `PartialEq` compared
  floats with `f64::eq` (`0.0 == -0.0`) while its `Hash` used `to_bits()`, a contract
  violation that could collapse `0.0` and `-0.0` onto one pool entry depending on the map's
  random seed (a seed-dependent test flake made it observable)
- `IndexOutOfRange` runtime error (with source span)
- Verify gains the `StructNew`/`ArrNew` operand-derived arity checks and the v3-opcode gate
  (a v3 opcode in a v1/v2 module is rejected)

### ⚠️ Breaking

- **`struct`, `for`, `in`, and `pub` become reserved words** (0.0.1/0.0.2 programs using them
  as identifiers must rename them; nothing else breaks — the prelude (`print`) is unchanged,
  explicit semicolons stay legal, and all 0.0.2 source programs compile as-is modulo these four)
- v3 opcode renumbering within the (previously reserved) 0xB0+ space only: `ArrSetGlobal` =
  0xB8 and `MakeRange` moved from 0xB8 to 0xB9. **No existing instruction changed its number or
  encoding** (BYTECODE.md §10's rule): every 0.0.1/0.0.2 instruction keeps its opcode, and v1
  / v2 `.flnc` files still execute unchanged

## 0.0.2 — Hermit Crab (2026-10-11) 🐚

The beginning of ownership: heap values get owners, errors start to flow, and semicolons start to retire.
Feature planning and design decisions: [docs/0.0.2/PLAN.md](docs/0.0.2/PLAN.md).

### ✨ Language Features

- **Ownership system**: `string` / `box<T>` have a single owner; `move` transfers explicitly and
  `clone` deep-copies; Copy types (`int` / `float` / `bool` / `unit` / function values)
  are unaffected; use of a moved value is rejected at compile time (`UseAfterMove`,
  `MaybeMovedAfterBranch`, etc., including loop back-edges)
- **`box<T>`**: `box expr` heap-allocates, `deref b` reads/writes the value inside the box,
  with deterministic deallocation (no GC); the set of allowed pointee types:
  `int` / `float` / `bool` / `string` / `box<U>` /
  `Result<T, E>`; values cannot be moved out of a box (`move deref b` is a compile error —
  use `clone deref b` if you need the value); in `deref b = v`, `b` must be a local box
  (writing through a global box reports `DerefAssignOfGlobalBox`)
- **`ref T`**: read-only borrowing, in function parameter position only — handles cannot escape,
  so no borrow checker is needed; the argument must be a variable; global arguments are
  copied via a temporary slot (`CloneGlobal` + temporary slot +
  `MakeRefLocal`); global initializers do not support ref arguments (`RefArgInGlobalInit`)
- **Error handling**: `Ok(v)` / `Err(e)` constructors, `Ok`/`Err` patterns in `choose`
  (both arms together are exhaustive; guarded arms do not count toward exhaustiveness),
  and the `?` propagation operator; the entry function
  (`main`) may return a `Result` — a trailing `Err` prints its payload to stderr and exits
  with code 1 (the exit code contract is unchanged)
- **ASI**: semicolons are optional; explicit semicolons remain legal; line-break sensitivity
  (joining statements on one line is still illegal); for cross-line continuation rules see
  [docs/0.0.2/ASI.md](docs/0.0.2/ASI.md)
- **`as` type casts** (temporary in 0.0.2, to be revisited after generics): the whitelist covers
  only `int` / `float` / `bool` → `string`; anything else (including identity casts) reports
  `UnsupportedCast { from, to }`; the result is a fresh owned string, sharing the same
  formatting helper as print (`fleen-vm/src/fmt.rs`)

### 🛠 Toolchain

- Bytecode v2: ownership instructions (`AllocBox` / `DerefBox` / `StoreDerefBox` /
  `MakeRefLocal` 0x80–0x83; `DupDeep` / `MoveLocal` / `CloneLocal` /
  `CloneGlobal` 0x90–0x93), Result instructions (0xA0–0xA4), and `ToStr` (0xA5);
  v2 modules can execute v1 instruction streams, while v2 instructions are forbidden in version=1 modules
  (specification: [docs/BYTECODE.md](docs/BYTECODE.md))
- `Value::Str(Rc<str>)` → `Str(Box<str>)` (exclusive ownership, paying off a temporary decision from 0.0.1)
- `span_map` promoted to a first-class component + runtime errors carry source line/column
  (`.fln` mode); errors propagated through a call chain point to the call site
- `print` gets its real built-in signature (variadic string; non-string arguments report
  `ArgTypeMismatch` with a hint to use `as string`); the typeck special case is removed
  (a known Hack from 0.0.1 — the known-Hacks list in `DESIGN.md` §18 is now empty)
- Implementation-level behavior details: `deref b = v` on a local box lowers to
  `v; AllocBox; StoreLocal b` (pointee replacement and whole-box replacement are observationally
  equivalent, so the compiler no longer emits `StoreDerefBox`); choose-Result lowers to an
  `IsErr` branch chain (a Result-choose with guarded arms or `otherwise` is rejected by typeck);
  `CloneGlobal` does not dereference handles
  (typeck forbids handles from entering globals)
- Security fixes: the `.flnc` decoder no longer preallocates unboundedly for malicious table
  lengths (since 0.0.1 an oversized length would abort the process; it is now downgraded to a
  decode error); verify rejects modules with empty function bodies
  (since 0.0.1 this would panic; it now reports `EmptyFunctionBody`)

### ⚠️ Breaking

- Assigning/passing owned values (`string` / `box<T>`) requires an explicit `move` or `clone`
  (in 0.0.1, `t = s` was a shallow shared copy; it is now a compile error)
- `move` / `clone` / `deref` / `as` become reserved words (in 0.0.1 they could be used as identifiers)
- `print(function value)`, allowed in 0.0.1, is now a compile error

## 0.0.1 — Swift Fox (2026-10-06) 🦊

The first milestone release: a **complete toolchain** from source to bytecode to execution.
An expression-oriented small language with a five-stage compiler, a static bytecode
verifier, and a stack-based virtual machine.

### Language at a Glance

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
    }

    0
}
```

```console
$ fleen-vm fib.fln
0
1
1
2
3
5
8
13
21
34
```

### ✨ Language Features

**Variables and Immutability**

- `x = 42` for mutable bindings and assignment; `const y = 42` is immutable —
  reassignment is rejected at compile time
- Optional type annotations: `x: int = 42`

**Type System**

- Basic types: `int` (64-bit) / `float` / `bool` / `string` / `unit`
- The `Result<T, U>` type
- **Functions are first-class citizens**, and function types can be annotated directly:
  `func apply(f: (int, int) -> int, a: int, b: int): int = f(a, b)`

**Control Flow Is Expression-Oriented** — every branch produces a value

- `if / elif / else` expressions
- `while` loops
- `choose` pattern matching: literal patterns, guarded patterns like `when x if x > 10`,
  and an `otherwise` fallback; non-exhaustive matching is a compile-time error

**Diagnostics Experience**

- All compile-time errors carry a source location (Span), and messages are actionable
- Runtime errors are clearly categorized: division by zero, integer overflow
  (checked arithmetic — no silent wraparound), and exceeding the recursion depth limit (1024)

**Deliberate Trade-offs in 0.0.1**: semicolons `;` must be written explicitly
(automatic semicolon insertion comes in a later version);
`?`, `struct`, `for`, generics, FFI, etc. are not yet included — see `SPEC.md` §15 for the full scope.

### 🛠 Toolchain

```
fib.fln ─► Lex ─► Parse ─► Resolve ─► Typeck ─► Lower ─► Codegen ─► fib.flnc
                                                                     │
                                       fleen-verify static checks ◄─┘
                                                                     │
                                                          fleen-vm executes
```

| Component | Responsibility |
|------|------|
| `fleen-compiler` | Five-stage compiler front end, emitting versioned `.flnc` bytecode modules |
| `fleen-verify` | A static safety net before execution: all-path stack depth analysis, jump targets must land on full instruction boundaries, range checks on constant/function/global indices, `const` globals writable only by the module initializer, no fall-off-end |
| `fleen-vm` | A stack-based virtual machine: call frames and local slots, first-class function calls, host built-ins; bytecode is **never executed without verification** |

A single-command entry point is provided in the repository:

```bash
cargo fln fib.fln     # compile → verify → execute, all in one step
cargo fln fib.flnc    # you can also run bytecode directly
```

Exit code contract: `0` success / `1` compile·verify·runtime error / `2` usage·IO error — scripts can rely on it.

### 🧪 Quality Assurance

- **321 tests**: unit tests + integration tests driven by per-stage valid/invalid fixture files +
  end-to-end tests (driving the real binaries and comparing stdout, exit codes, and stderr)
- E2E coverage of error paths: lexer/parser/name-resolution/type errors, `const` reassignment,
  division by zero, integer overflow, infinite recursion
- A four-piece quality gate: `cargo fmt --check` · `cargo clippy -D warnings` ·
  `cargo test` · `cargo doc` (configured in GitHub Actions)

### 📦 Installation

Build from source (requires Rust 1.85+, 2024 edition):

```bash
git clone https://github.com/hunter-hongg/fleen-lang.git
cd fleen-lang
cargo build --release
./target/release/fleen-vm examples/0.0.1/hello.fln
```

Prebuilt binaries: the release assets include a linux x86_64 archive
(containing the `fleen-compiler` / `fleen-verify` / `fleen-vm` executables) —
just unpack and run: `./fleen-vm fib.fln`.

### 🔜 What's Next

Following the design in `docs/DESIGN.md`: automatic semicolon insertion (ASI), `struct`, `for`,
generics, the `?` operator, and more will land in subsequent releases; see
`docs/BYTECODE.md` for the bytecode format specification and `docs/0.0.1/TICKETS.md` for the roadmap.
