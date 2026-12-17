# Graph Report - fleen  (2026-12-17)

## Corpus Check
- Large corpus: 575 files · ~805,873 words. Semantic extraction will be expensive (many Claude tokens). Consider running on a subfolder.

## Summary
- 5155 nodes · 13069 edges · 171 communities (156 shown, 15 thin omitted)
- Extraction: 91% EXTRACTED · 9% INFERRED · 0% AMBIGUOUS · INFERRED: 1182 edges (avg confidence: 0.76)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `36cfe88b`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Parser Unit Tests
- Typeck Error-Path Tests
- Typeck Success-Path Tests
- Resolver Integration Tests
- Enum Table & Coverage
- Span & Struct Registry
- Opcode Enum
- TypeckErrorKind Variants
- TokenKind & Lexer Tokens
- MirInstrKind Variants
- Parser Feature-Flag Tests
- VM Async & Channel Tests
- AST Declarations
- Fleenup Version Resolve & Pin
- Astro Pages & Navigation
- Fleenup Install & Release Index
- Lowering Tests
- VM Array & Opcode Tests
- Wasm Playground Entry
- Resolver HIR Nodes
- Lexer Interpolation Tests
- Verify Opcode Tests
- Resolver Assign Targets
- TypedExprHir Variants
- Fleenup CLI Commands
- ExprHir Variants
- VM Value & MapKey
- Std Source Resolver
- Parser ASI Boundary Tests
- Typeck Ownership State
- Parser Core
- Compiler Session Tests
- AST Expr Nodes
- Fleenup Self-Uninstall
- Lower Assertion Helpers
- VM Misc Tests
- Website Fleenup-Init Tests
- Session & Bytecode Entry
- Verify Misc Tests
- VM Call & Captured Fn
- Website npm Dependencies
- VM CLI Tests
- RuntimeErrorKind Variants
- Website Static Output Tests
- Fleenup Self-Update
- Resolver Scope & Bindings
- VM Compat Decode Tests
- Resolver Crate & Module
- Website Astro Components
- Fleenup Settings
- Website Decisions Generator
- Website Docs Generator
- Parser Errors & Pratt
- Website Releases Generator
- Flnc Serialization Errors
- Codegen Tests
- Bytecode Verifier
- TypedHir & TypeckError
- Website Release Components
- Lower choose_arm & Loop Edges
- Typeck Integration Tests
- Website Std Generator
- Compiler Diagnostics & CLI
- MIR Blocks & FnBuilder
- ResolveErrorKind
- VM Runtime Diagnostics
- Flint Manifest
- Codegen Core & Globals
- Builtin Signatures
- Lexer & LexError
- Fleenup Compat Link Tests
- Bytecode Module Metadata
- Website Download Generator
- Codegen Encoder & ConstPool
- Parser Feature Directives
- Stack Analysis
- VM E2E Tests
- Flint Resolve & Lock
- Lexer String Parts
- Fleenup-Init PowerShell
- Website Grammar Generator
- Verify Compiled-Program Tests
- Verify ConstPool Tests
- VM Value Variants
- VM Map & DeepFork
- Curry E2E Tests
- Website Lighthouse Audit
- Website Examples Generator
- Lower Loop Helpers
- MIR Instr & Location
- Lower Result Chain
- Async Scheduler
- Website Homepage Generator
- ParseErrorKind
- Flint CLI & Lock IO
- Fleenup-Init Shell
- FieldTypeTag
- FileId & SourceMap
- Flint E2E Tests
- CI Site Workflow
- VM CallFrame & FutureFrame
- Flint Build
- Flint CLI Tests
- Playground Wasm Build
- Compiler Integration Tests
- Lower For-Loop Tests
- Enum Probe Tests
- Verify CLI Tests
- Site Search Component
- MIR Top Level
- SourceMap Tests
- Typeck Map & Exhaustiveness
- VM Async Fixture Tests
- CI Release Workflow
- Playground Worker
- Astro Static Paths
- Lower Inline Iteration
- Parser Curried Arrow Tests
- Fleenup Shim Errors
- CI Main Workflow
- Fleenup Self-Uninstall Tests
- CI Release Matrix
- Flnc Reader/Writer
- Slot Allocation
- Typeck Partial-Apply Tests
- VM Value Formatting
- CI Workflow Header
- CI Release Needs Graph
- Astro Download Component
- LowerErrorKind
- Resolver Export Defs
- CI Release Trigger
- Playground Component
- Resolver Param-Enum Tests
- Verify Tuple Tests
- Typeck Curry Error Tests
- Verify Async Opcode Tests
- VM Enum Round-Trip Tests
- Flint CLI Commands
- CI Release Env
- Codegen ConstId
- Parser Item Nodes
- Parser Enum Decl Tests
- Std Source Collection
- CI Release Targets
- CI Release Publish
- Version Check Script
- Playground Wasm Binding
- Compiler Cargo Deps
- Website TSConfig
- Lower IterKind
- CI Static Checks
- CI Fleenup-Init Windows
- CI Version Matrix
- CI Versions Job
- CI Release Windows
- Six-Target Smoke Test
- Compiler Error Writer
- Flint Manifest Sections
- Astro Stub Page
- Astro Env Types
- Fleenup Cargo
- Pagefind Config

## God Nodes (most connected - your core abstractions)
1. `Span` - 249 edges
2. `parse_str()` - 203 edges
3. `compile_err()` - 181 edges
4. `err_kinds()` - 151 edges
5. `resolve_str()` - 148 edges
6. `compile_ok()` - 143 edges
7. `TypedExprHir` - 136 edges
8. `FuncId` - 124 edges
9. `enc()` - 123 edges
10. `TokenKind` - 110 edges

## Surprising Connections (you probably didn't know these)
- `future_value_is_opaque_and_does_not_grow_value()` --references--> `FuncId`  [INFERRED]
  fleen-vm/src/tests.rs → fleen-compiler/src/lower/mir.rs
- `std_probe_dump_is_pinned()` --calls--> `to_bytes()`  [INFERRED]
  fleen-vm/tests/std_byte_identity.rs → fleen-compiler/src/codegen/flnc.rs
- `self_update()` --references--> `download`  [INFERRED]
  fleenup/src/update.rs → website/package.json
- `func()` --references--> `ConstId`  [INFERRED]
  fleen-vm/src/tests.rs → fleen-compiler/src/codegen/bytecode.rs
- `module()` --references--> `FuncId`  [INFERRED]
  fleen-verify/src/tests.rs → fleen-compiler/src/lower/mir.rs

## Import Cycles
- 1-file cycle: `fleen-compiler/src/source_map.rs -> fleen-compiler/src/source_map.rs`
- 1-file cycle: `fleen-vm/src/diag.rs -> fleen-vm/src/diag.rs`
- 1-file cycle: `fleen-compiler/src/diag.rs -> fleen-compiler/src/diag.rs`
- 2-file cycle: `fleen-vm/src/frame.rs -> fleen-vm/src/value.rs -> fleen-vm/src/frame.rs`
- 2-file cycle: `fleenup/src/install.rs -> fleenup/src/resolve.rs -> fleenup/src/install.rs`
- 2-file cycle: `fleen-compiler/src/resolver/mod.rs -> fleen-compiler/src/resolver/modules.rs -> fleen-compiler/src/resolver/mod.rs`
- 2-file cycle: `fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-vm/src/fmt.rs`
- 2-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-compiler/src/source_map.rs -> fleen-compiler/src/lexer/token.rs`
- 2-file cycle: `fleen-compiler/src/lexer/lexer_impl.rs -> fleen-compiler/src/lexer/mod.rs -> fleen-compiler/src/lexer/lexer_impl.rs`
- 3-file cycle: `fleen-compiler/src/lower/mir.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-compiler/src/lower/mir.rs`
- 4-file cycle: `fleen-compiler/src/lower/mir.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-vm/src/frame.rs -> fleen-compiler/src/lower/mir.rs`
- 4-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-compiler/src/lower/mir.rs -> fleen-compiler/src/lexer/token.rs`
- 5-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-vm/src/frame.rs -> fleen-compiler/src/lower/mir.rs -> fleen-compiler/src/lexer/token.rs`
- 5-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-compiler/src/source_map.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-compiler/src/lower/mir.rs -> fleen-compiler/src/lexer/token.rs`

## Communities (171 total, 15 thin omitted)

### Community 0 - "Parser Unit Tests"
Cohesion: 0.02
Nodes (195): annotated_binding_still_parses_in_flag_on_file(), arrow_chain_in_binding_annotation(), asi_allman_braces(), asi_assign_shape_before_rbrace_is_statement(), asi_bare_expr_stmt_at_eof(), asi_binary_continues_across_lines(), asi_binding_before_rbrace(), asi_binding_in_when_arm_before_rbrace() (+187 more)

### Community 1 - "Typeck Error-Path Tests"
Cohesion: 0.02
Nodes (165): array_index_not_int(), array_literal_element_uniformity(), array_literal_unannotated_empty_is_error(), async_boundary_error_messages_are_actionable(), async_const_global_field_write_is_error(), async_deref_global_write_uses_existing_error(), async_error_does_not_poison_later_sync_functions(), async_global_field_write_is_error() (+157 more)

### Community 2 - "Typeck Success-Path Tests"
Cohesion: 0.02
Nodes (138): ADD_DECL, array_element_write_owned_rhs_requires_move(), array_element_write_typechecks(), array_in_box_and_result_and_ref_param(), array_index_read_type(), array_literal_annotated_empty_ok(), array_literal_elements_are_consuming_positions(), array_literal_nested_empty_with_annotation_ok() (+130 more)

### Community 3 - "Resolver Integration Tests"
Cohesion: 0.02
Nodes (146): async_result_return_maps_to_internal_result(), cross_enum_variant_name_reuse_is_allowed_but_first_enum_wins_bare(), destructure_all_prebound_is_assignment(), destructure_binds_fresh_names(), destructure_in_loop_assigns_outer_bindings(), destructure_in_nested_block_binds_fresh_names(), enum_ctor_call_resolves_with_payload_arity(), enum_ctor_path_resolves_same_module() (+138 more)

### Community 4 - "Enum Table & Coverage"
Cohesion: 0.04
Nodes (97): collect_pattern_bindings(), collect_pattern_bindings_into(), collect_result_side_payloads(), collect_variant_rows(), CoverageRow, enum_group_covers(), EnumEntry, EnumTable (+89 more)

### Community 5 - "Span & Struct Registry"
Cohesion: 0.09
Nodes (11): Span, .SYNTHETIC, bind_ctor_params(), StructEntry, tuple_type_name(), TypeChecker, as_func_type(), as_result_type() (+3 more)

### Community 6 - "Opcode Enum"
Cohesion: 0.02
Nodes (83): Opcode, AddrOf, AllocBox, ArrGet, ArrLen, ArrNew, ArrSetGlobal, ArrSetLocal (+75 more)

### Community 7 - "TypeckErrorKind Variants"
Cohesion: 0.02
Nodes (86): TypeckErrorKind, ArgTypeMismatch, ArityMismatch, ArityMismatchInPattern, ArrayTypeMismatch, AssignToMoved, AssignTypeMismatch, AsyncGlobalWrite (+78 more)

### Community 8 - "TokenKind & Lexer Tokens"
Cohesion: 0.02
Nodes (78): TokenKind, Addr, And, Arrow, As, Assign, Async, Await (+70 more)

### Community 9 - "MirInstrKind Variants"
Cohesion: 0.02
Nodes (81): MirInstrKind, AddrOf, AllocBox, ArrGet, ArrLen, ArrNew, ArrSetGlobal, ArrSetLocal (+73 more)

### Community 10 - "Parser Feature-Flag Tests"
Cohesion: 0.02
Nodes (81): arrow_chain_in_func_param_type_is_flag_off_error(), asi_block_expr_stmt_needs_leading_semi(), asi_double_semicolon_rejected(), asi_else_after_terminated_if_rejected(), asi_same_line_juxtaposition_rejected(), async_keywords_are_not_identifiers(), async_requires_func(), duplicate_body_param_is_rejected() (+73 more)

### Community 11 - "VM Async & Channel Tests"
Cohesion: 0.04
Nodes (67): a_failing_task_re_raises_at_the_join(), a_sync_sleep_does_not_leak_a_deadline_into_a_later_async_suspend(), all_tasks_blocked_on_channels_is_channel_deadlock(), async_fn_call_returns_a_future_and_await_unwraps_it(), async_run_joins_multiple_roots_to_completion(), await_chains_nested_async_calls(), await_involving_locals_survives_the_drive(), await_of_async_body_that_calls_run_completes() (+59 more)

### Community 12 - "AST Declarations"
Cohesion: 0.04
Nodes (72): Block, chain_atom(), ChooseArm, ConstDecl, CurriedBody, CurriedParam, CurriedSignature, Decl (+64 more)

### Community 13 - "Fleenup Version Resolve & Pin"
Cohesion: 0.07
Nodes (60): report_error(), temp_root(), find_pin_file(), find_pin_walks_up_from_nested_cwd(), installed_versions(), installed_versions_filters_staging_and_sorts(), list_lines(), list_lines_mark_both_sources() (+52 more)

### Community 14 - "Astro Pages & Navigation"
Cohesion: 0.06
Nodes (44): @astrojs/starlight, activeModule, headLinks, modData, headLinks, modData, headLinks, modData (+36 more)

### Community 15 - "Fleenup Install & Release Index"
Cohesion: 0.07
Nodes (64): check_std_version(), check_std_version_fails_on_mismatch_and_missing(), check_std_version_passes_on_match(), checked_version(), commit_staging(), compat_link_create_replaces_stale_entry_and_is_idempotent(), compat_link_is_relative_and_std_version_reads_through_it(), compat_std_link_at() (+56 more)

### Community 16 - "Lowering Tests"
Cohesion: 0.07
Nodes (70): find_func(), flat(), lower_addr_of_global_sets_flag_bit(), lower_addr_of_local_emits_addr_of(), lower_and_or_short_circuit(), lower_array_literal_in_global_init(), lower_async_fn_begins_with_asyncstart(), lower_binding_and_assign_slots() (+62 more)

### Community 17 - "VM Array & Opcode Tests"
Cohesion: 0.10
Nodes (68): arr_deep_clone_independence(), arr_get_negative_index_is_out_of_range(), arr_len_of_new_array(), arr_new_get_set_execution(), async_opcode_module(), await_on_a_non_future_is_future_expected(), builtin_call_module(), channel_send_accepts_ok_and_err_of_one_result_channel() (+60 more)

### Community 18 - "Wasm Playground Entry"
Cohesion: 0.06
Nodes (32): diag_for_stage(), Diagnostic, diags_for_stage(), err_output(), fleen_compiler::lexer::LexError, fleen_compiler::lower::LowerError, fleen_compiler::parser::ParseError, fleen_compiler::resolver::error::ResolveError (+24 more)

### Community 19 - "Resolver HIR Nodes"
Cohesion: 0.06
Nodes (59): BlockHir, ChooseArmHir, ConstDeclHir, DeclHir, Const, Func, Var, DestructureMode (+51 more)

### Community 20 - "Lexer Interpolation Tests"
Cohesion: 0.06
Nodes (56): crlf_is_single_newline(), dollar_elsewhere_is_an_ordinary_character(), dollar_escape_produces_literal_dollar(), error_backslash_at_eof_unchanged(), error_invalid_char(), error_invalid_escape(), error_newline_inside_interpolation_is_unterminated_string(), error_unclosed_interpolation_at_eof() (+48 more)

### Community 21 - "Verify Opcode Tests"
Cohesion: 0.04
Nodes (48): addr_of_global_out_of_range_rejected(), addr_of_global_verifies(), addr_of_local_slot_out_of_range_rejected(), ALLOC_BOX, ARR_GET, ARR_LEN, ARR_NEW, ARR_SET_GLOBAL (+40 more)

### Community 22 - "Resolver Assign Targets"
Cohesion: 0.12
Nodes (8): AssignTarget, Deref, DerefPtr, Field, Ident, Index, Resolver, type_contains_ref()

### Community 23 - "TypedExprHir Variants"
Cohesion: 0.04
Nodes (52): TypedExprHir, Add, Addr, And, ArrayLit, Assign, AssignDeref, AssignDerefPtr (+44 more)

### Community 24 - "Fleenup CLI Commands"
Cohesion: 0.05
Nodes (24): color_enabled(), color_enabled_honors_no_color_env(), color_enabled_honors_no_color_flag(), color_enabled_with(), AppError, Usage, Cli, Commands (+16 more)

### Community 25 - "ExprHir Variants"
Cohesion: 0.04
Nodes (50): ExprHir, Add, Addr, And, ArrayLit, Assign, AssignDeref, AssignDerefPtr (+42 more)

### Community 26 - "VM Value & MapKey"
Cohesion: 0.08
Nodes (27): MapKey, Value, Arr, Bool, Boxed, Cell, Channel, Enum (+19 more)

### Community 27 - "Std Source Resolver"
Cohesion: 0.09
Nodes (29): COMPILER_VERSION, diagnose_works(), embedded_always_available(), embedded_used_when_no_overrides(), ENV_LOCK, EnvGuard, FLINT_HOME, flint_home_std_used_when_env_var_absent() (+21 more)

### Community 28 - "Parser ASI Boundary Tests"
Cohesion: 0.10
Nodes (49): array_literal_continues_binding_across_lines(), array_literal_statement_after_explicit_semi(), blank_lines_collapse(), Boundary, boundary(), Drop, InsertSemi, break_before_rbrace_inserts_nothing() (+41 more)

### Community 29 - "Typeck Ownership State"
Cohesion: 0.10
Nodes (24): BindingId, collect_owned_local_uses(), Cx, Cx<'a>, has_otherwise(), IdentUse, Producer, Read (+16 more)

### Community 30 - "Parser Core"
Cohesion: 0.20
Nodes (3): keyword_name(), merge_arrow_return(), Parser

### Community 31 - "Compiler Session Tests"
Cohesion: 0.05
Nodes (11): STD_CRATE_NAME, STD_RESULT_MODULE_NAME, dependency_cannot_import_the_depending_project(), dependency_may_import_std(), dependency_may_use_its_own_private_items(), dependency_module_is_addressable_by_crate_name(), dependency_names_are_mangled_under_their_crate(), dependency_private_items_stay_private() (+3 more)

### Community 32 - "AST Expr Nodes"
Cohesion: 0.04
Nodes (45): Expr, Add, Addr, And, ArrayLit, Assign, Await, Block (+37 more)

### Community 33 - "Fleenup Self-Uninstall"
Cohesion: 0.09
Nodes (39): ANCHOR_END, ANCHOR_START, apply_profile_cleanup(), backup_path(), binary_file_name(), BinaryRemoval, Absent, Removed (+31 more)

### Community 34 - "Lower Assertion Helpers"
Cohesion: 0.08
Nodes (40): assert_payload_store_pairs(), assert_stack_depths_consistent(), count_kind(), lower_addr_of_array_element_is_unsupported_for_now(), lower_addr_of_box_interior_is_unsupported_for_now(), lower_addr_of_field_is_unsupported_for_now(), lower_block_entry_stack_depths_are_consistent(), lower_builtin_print_placeholder() (+32 more)

### Community 35 - "VM Misc Tests"
Cohesion: 0.10
Nodes (42): FuncId, add1(), add3(), arr_get_through_result_payload_reads_nested_map(), borrow_out_of_range_is_defensive(), call_and_return(), callvalue_total_must_equal_callee_params(), chained_partial_apply_extends_captures() (+34 more)

### Community 36 - "Website Fleenup-Init Tests"
Cohesion: 0.08
Nodes (22): buildInitChecksum(), buildPs1InitChecksum(), buildScriptChecksum(), SCRIPTS_DIR, WEBSITE_DIR, expectedTarget(), assertChecksumSidecar(), sha256() (+14 more)

### Community 37 - "Session & Bytecode Entry"
Cohesion: 0.11
Nodes (23): Bytecode, compile(), compile_pre_parsed(), CompileError, Codegen, Lex, Lower, Parse (+15 more)

### Community 38 - "Verify Misc Tests"
Cohesion: 0.11
Nodes (40): alloc_box_needs_a_value(), alloc_box_replaces_the_top_value_net_zero(), call_stack_effect(), clone_global_index_out_of_range(), const_index_out_of_range(), const_int_body(), deref_box_needs_a_box_on_the_stack(), deref_box_reads_the_pointee_and_keeps_the_box() (+32 more)

### Community 40 - "Website npm Dependencies"
Cohesion: 0.06
Nodes (40): astro, @astrojs/check, @astrojs/markdown-remark, lighthouse, playwright-core, sharp, typescript, dependencies (+32 more)

### Community 41 - "VM CLI Tests"
Cohesion: 0.09
Nodes (26): main(), usage(), Cli, help_exits_zero_and_lists_flags(), no_args_exits_2(), no_color_removes_ansi_from_runtime_error(), program_args_after_dashdash(), project_mode_still_works() (+18 more)

### Community 42 - "RuntimeErrorKind Variants"
Cohesion: 0.05
Nodes (39): RuntimeErrorKind, ArithmeticOverflow, ArithTypeMismatch, BadJumpTarget, BorrowOutOfRange, CallDepthExceeded, CastOperandNotScalar, ChannelDeadlock (+31 more)

### Community 43 - "Website Static Output Tests"
Cohesion: 0.06
Nodes (34): jobs, name, on, pull_request, push, branches, assertNoHorizontalScrollAt375(), cdpSession() (+26 more)

### Community 44 - "Fleenup Self-Update"
Cohesion: 0.11
Nodes (31): TargetEntry, FleenupHome, resolve_falls_back_to_home_then_user_profile(), resolve_prefers_fleenup_home_env(), current_manager_version(), download_via_curl(), find_manager_binary(), find_manager_binary_locates_fleenup_inside_tree() (+23 more)

### Community 45 - "Resolver Scope & Bindings"
Cohesion: 0.09
Nodes (14): Binding, BindingKind, Builtin, Const, Function, Parameter, Variable, Scope (+6 more)

### Community 46 - "VM Compat Decode Tests"
Cohesion: 0.09
Nodes (32): Const, Float, Int, Str, Module, v2_module_fixture(), function_name(), division_by_zero() (+24 more)

### Community 47 - "Resolver Crate & Module"
Cohesion: 0.14
Nodes (24): ImportDecl, build_module_table(), build_module_table_detects_cycle(), build_module_table_rejects_missing_module(), compute_import_cycles(), crate_dependency_graph(), crate_module_path(), crate_of_file() (+16 more)

### Community 48 - "Website Astro Components"
Cohesion: 0.07
Nodes (17): CrossModuleSnippet, E2eRef, Example, { example: e, locale = 'en' }, ExpectedOutput, ProjectFile, Props, { example: e, locale = 'en' } (+9 more)

### Community 49 - "Fleenup Settings"
Cohesion: 0.12
Nodes (21): escape_toml_string(), load_missing_file_returns_empty_settings(), load_reads_default_from_file(), parse_default_version(), parse_ignores_comments_and_blank_lines(), parse_ignores_unknown_key(), parse_kv(), parse_quoted_string() (+13 more)

### Community 50 - "Website Decisions Generator"
Cohesion: 0.14
Nodes (26): buildDecisions(), decisionsInPlan(), githubAnchor(), ROOT, readUtf8(), buildInternals(), extractBytecodeVersionTable(), extractPhasesTable() (+18 more)

### Community 51 - "Website Docs Generator"
Cohesion: 0.14
Nodes (32): assertVersionChapters(), bannerText(), brokenCrossLinks(), canonicalHead(), canonicalUrl(), chapterFiles(), cleanGenerated(), docsPath() (+24 more)

### Community 52 - "Parser Errors & Pratt"
Cohesion: 0.27
Nodes (3): ParseError, parse_expr(), Parser

### Community 53 - "Website Releases Generator"
Cohesion: 0.10
Nodes (25): buildReleases(), buildReleasesIndex(), countArtifacts(), demoteHeadings(), readReleaseMeta(), readReleaseVersions(), readRepoUrl(), readUtf8() (+17 more)

### Community 54 - "Flnc Serialization Errors"
Cohesion: 0.15
Nodes (23): decode_field_tag(), FlncError, from_bytes(), R<'a>, to_bytes(), array_program_flnc_round_trip(), compile_full(), enum_defs_append_only_keeps_v5_bytes_identical() (+15 more)

### Community 55 - "Codegen Tests"
Cohesion: 0.09
Nodes (18): array_u16_operand_round_trips_le(), compile_full_flagged(), FLAG_OFF_V7_EXPECTED_HEX, flag_on_without_partials_stays_v7(), flnc_accepts_v1_modules(), flnc_rejects_bad_version(), flnc_rejects_out_of_range_indices(), flnc_rejects_truncated_input() (+10 more)

### Community 56 - "Bytecode Verifier"
Cohesion: 0.06
Nodes (30): VerifyError, BadEntry, BadInstructionStream, BadOpcode, ConstIndexOutOfRange, DuplicateConst, EmptyFunctionBody, EnumIndexOutOfRange (+22 more)

### Community 57 - "TypedHir & TypeckError"
Cohesion: 0.11
Nodes (17): Hir, TypeckError, collect_named_type_refs(), RawEnumVariants, typeck(), typeck_with_features(), check_ownership(), collect_global_ids() (+9 more)

### Community 58 - "Website Release Components"
Cohesion: 0.10
Nodes (13): Props, Release, { release: r, locale = 'en' }, ld, Props, Release, { release: r, locale = 'en' }, { locale = 'en' } (+5 more)

### Community 59 - "Lower choose_arm & Loop Edges"
Cohesion: 0.21
Nodes (7): Alt, choose_arm_span(), dup_kind(), FnBodyCx<'a>, LoopEdges, strip_type_guard(), TypedExprChooseHir

### Community 60 - "Typeck Integration Tests"
Cohesion: 0.14
Nodes (28): binding_head_does_not_cover_other_arms_tuples(), cast_enum_to_string_is_rejected(), complementary_zero_payload_arms_are_exhaustive(), cross_position_pattern_gap_is_rejected(), enum_constructor_payload_type_mismatch_is_rejected(), enum_constructor_payload_variant_used_bare_is_arity_error(), enum_constructor_types_against_the_declaration(), eq_on_enum_values_is_rejected() (+20 more)

### Community 61 - "Website Std Generator"
Cohesion: 0.11
Nodes (25): buildStd(), changelogEntries(), commentBlockAbove(), firstMentionVersion(), INLINE_EXPORTS, MODULE_FILES, MODULES, parseEnumLine() (+17 more)

### Community 62 - "Compiler Diagnostics & CLI"
Cohesion: 0.12
Nodes (23): color_enabled(), color_enabled_honors_no_color_flag(), colorize(), colorize_only_marks_when_enabled(), line_col(), line_col_counts_chars_not_bytes(), locate(), locate_returns_line_text() (+15 more)

### Community 63 - "MIR Blocks & FnBuilder"
Cohesion: 0.15
Nodes (10): FnBuilder, UNKNOWN, BlockId, MirBlock, Terminator, Jump, JumpIfFalse, JumpIfTrue (+2 more)

### Community 64 - "ResolveErrorKind"
Cohesion: 0.08
Nodes (23): ResolveError, ResolveErrorKind, AddrOfImmutable, AddrOfInvalidPlace, AddrOfRefParam, AssignToImmutable, AssignToRefParam, BodyWithoutSignature (+15 more)

### Community 65 - "VM Runtime Diagnostics"
Cohesion: 0.14
Nodes (21): caret_run_matches_span_width(), carriage_return_is_invisible_in_the_block(), carriage_return_takes_no_column(), columns_count_chars_not_bytes(), compiler_source_map_and_vm_diag_agree(), counts_lines_from_newlines(), div_err(), error_without_any_location_prints_the_message_only() (+13 more)

### Community 66 - "Flint Manifest"
Cohesion: 0.16
Nodes (25): comments_and_quoted_hashes_are_handled(), Dependency, dependency_without_git_is_an_error(), Doc, duplicate_dependency_is_an_error(), err(), invalid_package_names(), is_valid_package_name() (+17 more)

### Community 67 - "Codegen Core & Globals"
Cohesion: 0.17
Nodes (27): codegen(), all_instructions_encode_with_expected_opcode_and_width(), backward_jump_offsets_resolve(), bad_jump_target_is_error(), builtin_keeps_placeholder_body(), builtin_span_map_stays_empty(), call_with_overflowing_func_id_is_error(), constants_deduped_across_functions() (+19 more)

### Community 68 - "Builtin Signatures"
Cohesion: 0.17
Nodes (25): BuiltinLowering, InlineIter, Intrinsic, MakeRange, BuiltinParam, Fixed, Schematic, Variadic (+17 more)

### Community 69 - "Lexer & LexError"
Cohesion: 0.12
Nodes (11): LexError, LexErrorKind, FloatOverflow, IntOverflow, InvalidChar, InvalidEscape, InvalidNumber, UnclosedInterpolation (+3 more)

### Community 70 - "Fleenup Compat Link Tests"
Cohesion: 0.13
Nodes (9): broken_compat_link_still_resolves_via_shim_injection(), compat_link_satisfies_compiler_tier2_resolution(), ENV_LOCK, EnvGuard, install_toolchain(), mismatched_std_behind_compat_link_is_a_hard_error(), mismatched_version(), set_home() (+1 more)

### Community 71 - "Bytecode Module Metadata"
Cohesion: 0.13
Nodes (24): EnumDefMeta, EnumVariantDefMeta, Func, Global, SpanEntry, StructDefMeta, V2_OPCODE_BASE, V3_OPCODE_BASE (+16 more)

### Community 72 - "Website Download Generator"
Cohesion: 0.16
Nodes (17): buildDownload(), downloadCommandFor(), humanSize(), readRepoUrl(), readVersionFacts(), releaseVersions(), ROOT, SCRIPTS_DIR (+9 more)

### Community 73 - "Codegen Encoder & ConstPool"
Cohesion: 0.18
Nodes (10): CodegenError, ConstPool, encode_func(), EncodedFunc, Encoder, fid_u16(), id_u16(), instr_size() (+2 more)

### Community 74 - "Parser Feature Directives"
Cohesion: 0.09
Nodes (12): BaseType, Bool, Float, Int, String, Unit, Feature, Curry (+4 more)

### Community 75 - "Stack Analysis"
Cohesion: 0.24
Nodes (19): analyze(), propagate(), call_value_argc(), const_index(), decode(), Decoded, enum_new_payload_count(), fallthrough() (+11 more)

### Community 76 - "VM E2E Tests"
Cohesion: 0.21
Nodes (22): compiled_bytecode_roundtrip_prints_expected_output(), corrupt_bytecode_is_rejected(), e2e_dir(), fln_files(), invalid_programs_fail_with_expected_error(), missing_input_file_exits_2(), normalize_lf(), project_curry_import_cross_module_runs() (+14 more)

### Community 77 - "Flint Resolve & Lock"
Cohesion: 0.18
Nodes (18): LockEntry, crate_dir_name(), crate_dir_name_from_urls(), expand(), fetch(), flint_home_falls_back_to_dot_flint_in_home(), FlintHome, git_head_commit() (+10 more)

### Community 78 - "Lexer String Parts"
Cohesion: 0.19
Nodes (9): interp_part_tokens_carry_the_file_id(), lex_error_span_carries_the_file_id(), Lexer<'a>, spans_carry_the_lexed_file_id(), tokenize_in_file(), StringPart, Expr, Lit (+1 more)

### Community 79 - "Fleenup-Init PowerShell"
Cohesion: 0.19
Nodes (22): Fail(), Fail-Usage(), Get-PathParts(), Get-Prop(), Get-ShimEntryPaths(), Get-WindowsArch(), Invoke-Download(), Invoke-Main() (+14 more)

### Community 80 - "Website Grammar Generator"
Cohesion: 0.15
Nodes (21): altPattern(), buildGrammar(), classify(), CONSTANT_KW, CONTROL_FLOW, crossCheckIsKeyword(), DECLARATION, DEFAULT_OUT (+13 more)

### Community 81 - "Verify Compiled-Program Tests"
Cohesion: 0.13
Nodes (21): compiled_ptr_program_verifies(), enum_new_depth_tracks_the_variant_payload_count(), enum_new_payload_count_mismatch_is_rejected(), enum_new_stack_effect_is_computed_from_enum_defs(), enum_opcodes_rejected_below_v6(), forged_enum_new_id_is_rejected(), forged_enum_new_variant_is_rejected(), new_map_rejected_below_v9() (+13 more)

### Community 82 - "Verify ConstPool Tests"
Cohesion: 0.16
Nodes (15): arr_get_needs_two_values(), arr_get_pop_form_balances(), arr_len_keeps_array_and_pushes_int(), arr_len_needs_an_array(), arr_new_depth_matches_operand(), arr_set_global_gid_out_of_range(), arr_set_local_pops_two(), arr_set_local_slot_out_of_range() (+7 more)

### Community 83 - "VM Value Variants"
Cohesion: 0.09
Nodes (20): PayloadKind, Arr, Bool, Boxed, Cell, Channel, Enum, Float (+12 more)

### Community 84 - "VM Map & DeepFork"
Cohesion: 0.12
Nodes (13): func_clone_deep_copies_captures_and_display_is_bare(), MapCell, deep_fork_kind(), DeepFork, Channel, Future, Ptr, MAX_CALL_DEPTH (+5 more)

### Community 85 - "Curry E2E Tests"
Cohesion: 0.21
Nodes (18): collect_fln(), compile_and_run_project(), compile_project(), e2e_curry_demo(), e2e_curry_invalid(), e2e_dir(), e2e_partial_flow(), e2e_project_curry_flagoff_import() (+10 more)

### Community 86 - "Website Lighthouse Audit"
Cohesion: 0.10
Nodes (11): DIST, MIME, WEBSITE, CHROME, chromeProc, DIST, MIME, PAGES (+3 more)

### Community 87 - "Website Examples Generator"
Cohesion: 0.20
Nodes (20): buildExamples(), buildFileExample(), buildFileTree(), buildProjectExample(), walk(), detectE2e(), firstLineSummary(), firstParagraph() (+12 more)

### Community 88 - "Lower Loop Helpers"
Cohesion: 0.12
Nodes (20): MirFunc, assert_shared_fallback_block(), find_for_incr_block(), instr_kinds(), lower_array_literal_elements_then_arrnew(), lower_choose_tuple_pattern_binds_each_position(), lower_destructure_assignment_nested_writes_the_pre_bound_slots(), lower_destructure_assignment_writes_the_pre_bound_slots() (+12 more)

### Community 89 - "MIR Instr & Location"
Cohesion: 0.20
Nodes (13): MirInstr, arr_len_u16(), check_destructure_targets(), emit_partial_capture_args(), inits_in_decl_order(), Location, Global, Local (+5 more)

### Community 90 - "Lower Result Chain"
Cohesion: 0.21
Nodes (15): emit_leaf_test(), enum_payload_ty(), EnumScr, fail_cleanup_block(), FailEdge, merge_interp_parts(), pop_parked(), push_attempt_by_ctor() (+7 more)

### Community 91 - "Async Scheduler"
Cohesion: 0.19
Nodes (7): parked(), promote_timers_moves_every_due_task_to_ready(), promote_timers_orders_by_deadline_not_insertion_order(), Scheduler, Task, JoinWait, mono_ms()

### Community 92 - "Website Homepage Generator"
Cohesion: 0.20
Nodes (18): buildHomepage(), dedent(), extractFencedBlock(), extractFunc(), extractHighlights(), readJson(), readMeta(), readRepoUrl() (+10 more)

### Community 93 - "ParseErrorKind"
Cohesion: 0.11
Nodes (15): ParseErrorKind, DuplicateFeature, DuplicateParam, Expected, ExpectedFieldColon, ExpectedSemiOrNewStmt, FeatureDirectiveMisplaced, FuncFormForbiddenInCurryFile (+7 more)

### Community 94 - "Flint CLI & Lock IO"
Cohesion: 0.30
Nodes (17): read_lock(), write_lock(), AppError, Fatal, Usage, Cli, cmd_build(), cmd_check() (+9 more)

### Community 95 - "Fleenup-Init Shell"
Cohesion: 0.23
Nodes (18): cleanup(), detect_target(), die(), is_version(), json_str_field(), main(), manager_entry(), msg() (+10 more)

### Community 96 - "FieldTypeTag"
Cohesion: 0.11
Nodes (16): FieldTypeTag, Array, Bool, Box, Enum, Float, Func, Int (+8 more)

### Community 97 - "FileId & SourceMap"
Cohesion: 0.14
Nodes (11): t06_partial_apply_operand_overflow_is_a_lower_error(), u06_global_box_deref_assign_is_rejected(), resolve_module_with_table(), FileId, .SYNTHETIC, SourceFile, compiling_unregistered_root_panics(), param_enum_import_resolves_cross_module() (+3 more)

### Community 98 - "Flint E2E Tests"
Cohesion: 0.35
Nodes (14): BIN, crate_toml(), dependency_toml(), flint_async_and_channel_projects_run_and_test(), flint_dependency_graph_cycle_is_reported(), flint_missing_dependency_module_reports_tried_paths(), flint_new_scaffolds_and_runs_hello(), flint_private_dependency_item_is_rejected_cross_crate() (+6 more)

### Community 99 - "CI Site Workflow"
Cohesion: 0.11
Nodes (18): runs-on, steps, timeout-minutes, GH_TOKEN, build, env, name, run (+10 more)

### Community 100 - "VM CallFrame & FutureFrame"
Cohesion: 0.18
Nodes (5): CallFrame, FutureFrame, FutureState, Resumable, ChannelInner

### Community 101 - "Flint Build"
Cohesion: 0.24
Nodes (14): build_project(), BuildError, collect_fln(), load_manifest(), push(), push_entry(), push_plain(), render_compile_error() (+6 more)

### Community 102 - "Flint CLI Tests"
Cohesion: 0.32
Nodes (13): BIN, FLINT_HOME, help_exits_zero_and_lists_subcommands_and_exit_codes(), new_and_check_smoke(), no_color_removes_ansi_on_compile_error(), no_subcommand_exits_2(), quiet_suppresses_program_stdout(), quiet_suppresses_tool_messages() (+5 more)

### Community 103 - "Playground Wasm Build"
Cohesion: 0.13
Nodes (11): cargoToml, fleenGrammarPath, REPO_ROOT, repoMatch, repoUrl, buildPlaygroundWasm(), CRATE, OUT_DIR (+3 more)

### Community 104 - "Compiler Integration Tests"
Cohesion: 0.14
Nodes (3): hello_fln_compiles_to_bytecode(), lock_render_is_canonical_and_sorted(), render_lock()

### Community 105 - "Lower For-Loop Tests"
Cohesion: 0.34
Nodes (14): kinds_of(), lower_for_array_desugar_instruction_by_instruction(), lower_for_range_desugar_uses_range_bounds_once(), lower_inline_iter_args_evaluated_once(), lower_inline_iter_filter_emits_conditional_push(), lower_inline_iter_fold_uses_accumulator_slot(), lower_inline_iter_head_reenters_only_via_back_edge(), lower_inline_iter_map_emits_call_and_push() (+6 more)

### Community 106 - "Enum Probe Tests"
Cohesion: 0.21
Nodes (12): compile_sources(), cross_module_enum_variant_resolves(), cross_module_private_enum_is_rejected(), duplicate_enum_and_struct_name_is_rejected(), enum_pattern_in_choose_is_still_parser_rejected(), enum_payload_bare_types_resolve(), error_text(), same_module_enum_variant_resolves() (+4 more)

### Community 107 - "Verify CLI Tests"
Cohesion: 0.29
Nodes (11): BIN, help_exits_zero_and_lists_flags(), missing_file_exits_2(), no_color_removes_ansi_on_error(), project_flag_is_accepted_noop(), quiet_suppresses_pass_line(), run(), run_env() (+3 more)

### Community 108 - "Site Search Component"
Cohesion: 0.14
Nodes (5): dataAttributes, pagefindTranslations, SiteSearch, closeModal(), onClick()

### Community 109 - "MIR Top Level"
Cohesion: 0.25
Nodes (8): Mir, MirEnumDef, MirEnumVariantDef, MirGlobal, MirStructDef, FnBodyCx, lower(), LowerCtx

### Community 110 - "SourceMap Tests"
Cohesion: 0.37
Nodes (10): add_file_assigns_contiguous_ids_from_zero(), columns_count_chars_and_skip_cr_per_file(), cr_is_invisible_in_rendered_block(), line_col_per_file(), multiline_span_caret_stops_at_first_line(), out_of_range_and_mid_char_offsets_clamp(), out_of_range_span_renders_one_caret(), render_location_names_the_file_per_span() (+2 more)

### Community 111 - "Typeck Map & Exhaustiveness"
Cohesion: 0.14
Nodes (13): is_owned_exhaustive(), last_binding_ty(), map_contains_walks_key_and_value(), map_is_never_inferred_from_an_int_literal(), map_is_owned_for_every_element(), map_literal_infers_a_copy_tuple_value(), map_literal_infers_key_and_value_from_first_entry(), map_ty() (+5 more)

### Community 112 - "VM Async Fixture Tests"
Cohesion: 0.16
Nodes (14): async_fixture(), async_host_func(), async_worker_func(), cold_frame_starts_at_pc_zero_with_padded_locals(), drive_frames(), nested_future_survives_an_outer_snapshot(), resume_counts_toward_the_call_depth_limit(), resume_pc_beyond_the_code_is_caught_by_the_dispatch() (+6 more)

### Community 113 - "CI Release Workflow"
Cohesion: 0.29
Nodes (14): steps, steps, steps, steps, name, run, shell, uses (+6 more)

### Community 114 - "Playground Worker"
Cohesion: 0.32
Nodes (13): enqueue(), ensureWorker(), failResult(), finishCurrent(), initAll(), newWorker(), renderDiagnostics(), runSource() (+5 more)

### Community 115 - "Astro Static Paths"
Cohesion: 0.19
Nodes (7): page, relatedPages, sectionHtml, descriptions, titles, descriptions, titles

### Community 116 - "Lower Inline Iteration"
Cohesion: 0.19
Nodes (6): InlineIterKind, Filter, Fold, FoldR, Map, Take

### Community 117 - "Parser Curried Arrow Tests"
Cohesion: 0.15
Nodes (12): arrow_chain_right_associates_and_flattens(), curried_sig_type(), future_return_type_chains(), grouped_arrow_param_stays_nested(), grouped_zero_param_return_stays_nested(), legacy_sugar_merges_function_typed_return_only_in_flag_on_files(), single_arrow_type_canonicalizes(), three_deep_arrow_chain_flattens() (+4 more)

### Community 118 - "Fleenup Shim Errors"
Cohesion: 0.18
Nodes (9): argv0_accepts_names_paths_and_extensions(), ShimError, InvalidVersion, MissingBinary, MissingToolchain, NoActiveToolchain, Resolve, UnknownToolName (+1 more)

### Community 119 - "CI Main Workflow"
Cohesion: 0.27
Nodes (13): steps, steps, steps, steps, if, name, run, shell (+5 more)

### Community 120 - "Fleenup Self-Uninstall Tests"
Cohesion: 0.29
Nodes (9): tool_file_name(), ANCHOR_END, ANCHOR_START, bin_name(), cli_self_uninstall_rejects_a_corrupt_anchor_without_deleting_the_manager(), cli_self_uninstall_removes_anchor_and_backs_up_profile(), shim_name(), uninstall() (+1 more)

### Community 121 - "CI Release Matrix"
Cohesion: 0.18
Nodes (12): runs-on, strategy, name, runs-on, strategy, timeout-minutes, jobs, check (+4 more)

### Community 122 - "Flnc Reader/Writer"
Cohesion: 0.18
Nodes (4): MAGIC, R, READ_VERSIONS, W

### Community 123 - "Slot Allocation"
Cohesion: 0.44
Nodes (5): allocate_slots(), collect_block(), collect_expr(), collect_pattern_slots(), SlotAlloc

### Community 124 - "Typeck Partial-Apply Tests"
Cohesion: 0.31
Nodes (11): async_partial_keeps_the_future_at_the_final_call(), binding_init(), compile_ok_flagged(), degenerate_zero_arg_partial_yields_the_function_itself(), full_call_type_and_marker_unchanged_under_flag(), genuine_function_value_statement_stays_legal(), partial_flows_into_a_higher_order_parameter_and_is_called_there(), partial_of_fixed_builtin_is_the_remaining_function() (+3 more)

### Community 125 - "VM Value Formatting"
Cohesion: 0.35
Nodes (10): bool_false(), bool_true(), float_fractional(), float_negative(), float_whole(), fmt_scalar(), int_negative(), int_positive() (+2 more)

### Community 126 - "CI Workflow Header"
Cohesion: 0.18
Nodes (8): name, on, pull_request, push, branches, tags, check-smoke-targets.sh script, validate-meta.sh script

### Community 127 - "CI Release Needs Graph"
Cohesion: 0.18
Nodes (11): needs, runs-on, timeout-minutes, needs, runs-on, timeout-minutes, jobs, build-macos-arm (+3 more)

### Community 128 - "Astro Download Component"
Cohesion: 0.24
Nodes (4): { locale = 'en' }, Props, stdSteps, collections

### Community 129 - "LowerErrorKind"
Cohesion: 0.20
Nodes (10): LowerErrorKind, ComplexGlobalInit, GlobalBoxDerefAssign, IndirectCallInGlobalInit, InterpConcatMissing, InvalidOperand, PartialArityOverflow, RefArgInGlobalInit (+2 more)

### Community 130 - "Resolver Export Defs"
Cohesion: 0.27
Nodes (8): ExportDef, ExportKind, Const, Enum, Func, Global, Struct, exports_of_ast()

### Community 131 - "CI Release Trigger"
Cohesion: 0.20
Nodes (8): name, on, push, workflow_dispatch, permissions, contents, tags, package-release.sh script

### Community 132 - "Playground Component"
Cohesion: 0.20
Nodes (6): { locale = 'en' }, P2_PRESETS, Props, snippets, Props, { source, runLabel, runningLabel, outputLabel }

### Community 133 - "Resolver Param-Enum Tests"
Cohesion: 0.22
Nodes (9): param_enum_duplicate_type_param_is_error(), param_type_param_not_in_binding_scope(), resolve_err_kinds(), resolve_ref_global_var_rejected(), resolve_ref_local_var_rejected(), resolve_ref_param_nested_rejected(), resolve_ref_param_pattern_shadow_rejected(), resolve_ref_param_rebind_rejected() (+1 more)

### Community 134 - "Verify Tuple Tests"
Cohesion: 0.25
Nodes (9): tuple_get_index_is_not_a_verify_operand(), tuple_get_stack_shape_is_checked(), tuple_is_and_payload_stack_shapes_are_checked(), tuple_new_arity_below_two_is_rejected(), tuple_new_verifies_in_a_v10_module(), tuple_opcodes_rejected_below_v10(), v10_module_is_accepted_by_the_reader(), v10_tuple_main_code() (+1 more)

### Community 135 - "Typeck Curry Error Tests"
Cohesion: 0.25
Nodes (8): compile_err_flagged(), discarded_partial_error_renders_the_arrow_spelling(), discarded_partial_is_an_error(), owned_arg_without_move_still_rejected_for_a_partial(), partial_of_ptr_param_function_is_rejected(), partial_of_ref_param_function_is_rejected(), partial_of_trusted_function_is_rejected(), too_many_args_stays_arity_mismatch_under_flag()

### Community 136 - "Verify Async Opcode Tests"
Cohesion: 0.25
Nodes (7): v4_async_single_op(), v4_channel_min_depths_are_enforced(), v4_channel_module(), v4_channel_opcode_in_v3_module_rejected(), v4_channel_stack_effects_verify(), v4_poll_stack_effect_verifies(), v4_suspend_stack_effect_verifies()

### Community 137 - "VM Enum Round-Trip Tests"
Cohesion: 0.25
Nodes (8): enum_eq_is_defensively_rejected(), enum_new_forged_enum_id_is_defensively_rejected(), enum_new_forged_variant_id_is_defensively_rejected(), enum_new_is_and_payload_round_trip(), enum_payload_index_out_of_range_is_defensively_rejected(), enum_payload_variant_mismatch_is_defensively_rejected(), enum_value_moves_out_of_its_slot(), enum_vm_module()

### Community 138 - "Flint CLI Commands"
Cohesion: 0.29
Nodes (7): Commands, Build, Check, Exec, New, Run, Test

### Community 139 - "CI Release Env"
Cohesion: 0.29
Nodes (7): env, needs, runs-on, timeout-minutes, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER, build-linux

### Community 140 - "Codegen ConstId"
Cohesion: 0.33
Nodes (3): ConstId, call_path_error_picks_the_call_entry_not_the_next_instruction(), print_builtin_dereferences_handle_argument()

### Community 141 - "Parser Item Nodes"
Cohesion: 0.33
Nodes (6): Item, Break, Continue, Decl, Expr, Import

### Community 142 - "Parser Enum Decl Tests"
Cohesion: 0.33
Nodes (6): parse_enum_decl_named_result_with_two_type_params(), parse_enum_decl_one_type_param(), parse_enum_decl_two_type_params_and_trailing_comma(), parse_enum_pub_with_type_params(), parse_enum_type_param_used_in_variant_payload(), type_param_names()

### Community 143 - "Std Source Collection"
Cohesion: 0.40
Nodes (5): parse_shipped_std_result_module(), collect_std_files(), files(), files_from_dir(), std_declares_no_enums_outside_result()

### Community 144 - "CI Release Targets"
Cohesion: 0.33
Nodes (6): strategy, shortname, target, include, fail-fast, matrix

### Community 145 - "CI Release Publish"
Cohesion: 0.33
Nodes (6): GH_TOKEN, publish, needs, runs-on, steps, env

### Community 146 - "Version Check Script"
Cohesion: 0.47
Nodes (4): read_version(), semver_max(), check-versions.sh script, versions

### Community 148 - "Compiler Cargo Deps"
Cohesion: 0.90
Nodes (5): fleen-compiler, fleen-verify, fleen-vm, fleen-wasm, flint-cli

### Community 149 - "Website TSConfig"
Cohesion: 0.40
Nodes (4): astro/tsconfigs/strict, exclude, extends, include

### Community 151 - "Lower IterKind"
Cohesion: 0.50
Nodes (3): IterKind, Array, Range

### Community 153 - "CI Static Checks"
Cohesion: 0.50
Nodes (4): name, runs-on, timeout-minutes, fleenup-init-static

### Community 154 - "CI Fleenup-Init Windows"
Cohesion: 0.50
Nodes (4): name, runs-on, timeout-minutes, fleenup-init-windows

### Community 155 - "CI Version Matrix"
Cohesion: 0.50
Nodes (4): os, shortname, target, include

### Community 156 - "CI Versions Job"
Cohesion: 0.50
Nodes (4): versions, name, runs-on, timeout-minutes

### Community 157 - "CI Release Windows"
Cohesion: 0.50
Nodes (4): needs, runs-on, timeout-minutes, build-windows

### Community 158 - "Six-Target Smoke Test"
Cohesion: 0.50
Nodes (3): FLEENUP_RELEASES_JSON, PATH, smoke-six-targets.sh script

### Community 161 - "Flint Manifest Sections"
Cohesion: 0.67
Nodes (3): Section, Dependencies, Package

## Knowledge Gaps
- **865 isolated node(s):** `Resumable`, `Filter`, `Fold`, `FoldR`, `Map` (+860 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 1589 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **15 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Span` connect `Span & Struct Registry` to `Resolver Export Defs`, `Enum Table & Coverage`, `TypeckErrorKind Variants`, `TokenKind & Lexer Tokens`, `AST Declarations`, `Parser Item Nodes`, `Resolver HIR Nodes`, `Lexer Interpolation Tests`, `Resolver Assign Targets`, `TypedExprHir Variants`, `ExprHir Variants`, `Parser ASI Boundary Tests`, `Typeck Ownership State`, `Parser Core`, `AST Expr Nodes`, `Lower Assertion Helpers`, `Session & Bytecode Entry`, `Typeck Type & Errors`, `Resolver Scope & Bindings`, `Resolver Crate & Module`, `Parser Errors & Pratt`, `Codegen Tests`, `TypedHir & TypeckError`, `Lower choose_arm & Loop Edges`, `MIR Blocks & FnBuilder`, `ResolveErrorKind`, `Lexer & LexError`, `Bytecode Module Metadata`, `Codegen Encoder & ConstPool`, `Parser Feature Directives`, `Lexer String Parts`, `MIR Instr & Location`, `Lower Result Chain`, `ParseErrorKind`, `FileId & SourceMap`, `Flint Build`, `Lower For-Loop Tests`, `MIR Top Level`, `SourceMap Tests`, `Lower Inline Iteration`?**
  _High betweenness centrality (0.235) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Span` (e.g. with `.record_span()` and `unify()`) actually correct?**
  _`Span` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Resumable`, `Filter`, `Fold` to the rest of the system?**
  _865 weakly-connected nodes found - possible missing edges._
- **Should `Parser Unit Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.01945716959755677 - nodes in this community are weakly interconnected._
- **Why does `self_update()` connect `Fleenup Self-Update` to `Website npm Dependencies`, `Fleenup Install & Release Index`?**
  _High betweenness centrality (0.184) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `parse_str()` (e.g. with `parse_empty_array_literal_parses()` and `parse_empty_map_literal_parses()`) actually correct?**
  _`parse_str()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `Typeck Error-Path Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.02187730968218773 - nodes in this community are weakly interconnected._