# Graph Report - fleen  (2026-12-26)

## Corpus Check
- Large corpus: 595 files · ~873,509 words. Semantic extraction will be expensive (many Claude tokens). Consider running on a subfolder.

## Summary
- 5321 nodes · 13598 edges · 161 communities (145 shown, 16 thin omitted)
- Extraction: 91% EXTRACTED · 9% INFERRED · 0% AMBIGUOUS · INFERRED: 1240 edges (avg confidence: 0.75)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Parser Arrow & ASI Tests
- Typeck Array & Async Tests
- Typeck Array Errors
- Resolver Destructuring Tests
- Parser AST Expr Nodes
- HIR Expression Nodes
- Typed HIR Type Nodes
- Type Inference Engine
- Flint Build & Manifest
- Parser AST Declarations
- Typeck Error Kinds
- Bytecode Opcodes
- VM Async & Channel Tests
- MIR Instruction Kinds
- Lexer Token Kinds
- Parser ASI Tests
- Fleenup Installer
- Lowering Tests
- Website Std Reference
- Lexer Escape Handling
- VM Array & Opcode Tests
- Wasm Playground Entry
- Resolver Expression Pass
- Typed HIR Expr Nodes
- Ownership Checker
- Bytecode Stack Verifier
- Verifier Address Tests
- VM Call Frame Tests
- Fleenup Toolchain Resolver
- VM CLI Driver
- Std Module Resolver
- ASI Boundary Rules
- Flint CLI Tests
- VM Runtime Errors
- VM Builtin Dispatch
- Compiler Module Tests
- Fleenup CLI
- Fleenup Self Uninstall
- Init Script Tests
- Compiler Public API
- Typeck Integration Tests
- Verifier Stack Tests
- Website Dependencies
- VM Map Values
- Bytecode Constants
- Lowering Stack Tests
- Static Output Tests
- Fleenup Update
- Lowering Enum Payloads
- Resolver Scopes
- Website Example Detail
- VM Diagnostics
- Fleenup Shim
- Fleenup Settings
- Website Internals Build
- Website Docs Build
- Codegen Flnc Tests
- Codegen Opcode Tests
- Codegen Array Tests
- Website Releases Build
- Resolver Module Table
- Website Release Detail
- Website Std Build
- Lowering Control Flow
- Lowering Inline Iterators
- Resolver Error Kinds
- Typeck Builtins
- VM Async & Channels
- Lexer Errors
- Website Download Build
- Verifier Select Tests
- VM End-to-End Tests
- Source Map
- Verifier Array Tests
- Windows Init Script
- Website Grammar Build
- Bytecode Encoder
- VM Value Kinds
- VM Call Frames
- Curry End-to-End Tests
- Lighthouse Audit
- Website Examples Build
- Parser Error Kinds
- Website Homepage Build
- Bytecode Field Tags
- Lexer Core
- Lowering Slots
- Async Executor
- VM Value Formatting
- Shell Init Script
- VM Legacy Fixture Tests
- Site Workflow
- Lowering Jump Tests
- Compat Link Tests
- Bytecode Compat Tests
- Playground Build
- Lexer File Spans
- Lowering For-Desugar Tests
- Enum Probe Tests
- Website Search
- Typeck Map Tests
- VM Async Fixture Tests
- Release Workflow Steps
- Playground Worker Script
- Website Internals Page
- Lowering Inline Iter Calls
- Parser Arrow Chain Tests
- CI Workflow Steps
- Self Uninstall Tests
- VM Box Tests
- Fleenup Library
- CI Jobs
- Flnc File Format
- Typeck Partial Tests
- CI Triggers
- Release Build Matrix
- Website Download Page
- MIR Enum Definitions
- Lowering Error Kinds
- Resolver Export Defs
- Release Workflow Triggers
- Website Playground Page
- Resolver Ref Tests
- Verifier Tuple Tests
- Typeck Partial Errors
- Verifier Channel Tests
- Lowering Destructure Tests
- Release Linker Env
- Lowering Index Tests
- Parser Enum Tests
- Std Source Embedding
- Release Matrix Targets
- Release Publish Job
- Version Check Script
- Playground Web Worker
- Verifier V10 Select Tests
- Verifier Map Tests
- Workspace Manifest
- Website TS Config
- CI Init Static Job
- CI Init Windows Job
- CI Target Matrix
- CI Version Facts Job
- Release Windows Job
- Six-Target Smoke Script
- Compiler Error Listing
- Lowering Continue Tests
- Resolver Param Enum Tests
- Website Stub Page
- Website Env Types
- Typeck Select Tests
- Fleenup Manifest
- Pagefind Config Types

## God Nodes (most connected - your core abstractions)
1. `Span` - 252 edges
2. `parse_str()` - 206 edges
3. `compile_err()` - 191 edges
4. `err_kinds()` - 153 edges
5. `resolve_str()` - 149 edges
6. `compile_ok()` - 148 edges
7. `TypedExprHir` - 147 edges
8. `enc()` - 134 edges
9. `FuncId` - 129 edges
10. `u32b()` - 115 edges

## Surprising Connections (you probably didn't know these)
- `std_probe_dump_is_pinned()` --calls--> `to_bytes()`  [INFERRED]
  fleen-vm/tests/std_byte_identity.rs → fleen-compiler/src/codegen/flnc.rs
- `self_update()` --references--> `download`  [INFERRED]
  fleenup/src/update.rs → website/package.json
- `call_path_error_picks_the_call_entry_not_the_next_instruction()` --references--> `ConstId`  [INFERRED]
  fleen-vm/src/tests.rs → fleen-compiler/src/codegen/bytecode.rs
- `func()` --references--> `ConstId`  [INFERRED]
  fleen-vm/src/tests.rs → fleen-compiler/src/codegen/bytecode.rs
- `print_builtin_dereferences_handle_argument()` --references--> `ConstId`  [INFERRED]
  fleen-vm/src/tests.rs → fleen-compiler/src/codegen/bytecode.rs

## Import Cycles
- 1-file cycle: `fleen-compiler/src/source_map.rs -> fleen-compiler/src/source_map.rs`
- 1-file cycle: `fleen-compiler/src/diag.rs -> fleen-compiler/src/diag.rs`
- 1-file cycle: `fleen-vm/src/diag.rs -> fleen-vm/src/diag.rs`
- 2-file cycle: `fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-vm/src/fmt.rs`
- 2-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-compiler/src/source_map.rs -> fleen-compiler/src/lexer/token.rs`
- 2-file cycle: `fleen-compiler/src/lexer/lexer_impl.rs -> fleen-compiler/src/lexer/mod.rs -> fleen-compiler/src/lexer/lexer_impl.rs`
- 2-file cycle: `fleen-compiler/src/resolver/mod.rs -> fleen-compiler/src/resolver/modules.rs -> fleen-compiler/src/resolver/mod.rs`
- 2-file cycle: `fleen-vm/src/frame.rs -> fleen-vm/src/value.rs -> fleen-vm/src/frame.rs`
- 2-file cycle: `fleenup/src/install.rs -> fleenup/src/resolve.rs -> fleenup/src/install.rs`
- 3-file cycle: `fleen-compiler/src/lower/mir.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-compiler/src/lower/mir.rs`
- 4-file cycle: `fleen-compiler/src/lower/mir.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-vm/src/frame.rs -> fleen-compiler/src/lower/mir.rs`
- 4-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-compiler/src/lower/mir.rs -> fleen-compiler/src/lexer/token.rs`
- 5-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-compiler/src/source_map.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-compiler/src/lower/mir.rs -> fleen-compiler/src/lexer/token.rs`
- 5-file cycle: `fleen-compiler/src/lexer/token.rs -> fleen-vm/src/fmt.rs -> fleen-vm/src/value.rs -> fleen-vm/src/frame.rs -> fleen-compiler/src/lower/mir.rs -> fleen-compiler/src/lexer/token.rs`

## Communities (161 total, 16 thin omitted)

### Community 0 - "Parser Arrow & ASI Tests"
Cohesion: 0.02
Nodes (198): annotated_binding_still_parses_in_flag_on_file(), arrow_chain_in_binding_annotation(), asi_allman_braces(), asi_assign_shape_before_rbrace_is_statement(), asi_bare_expr_stmt_at_eof(), asi_binary_continues_across_lines(), asi_binding_before_rbrace(), asi_binding_in_when_arm_before_rbrace() (+190 more)

### Community 1 - "Typeck Array & Async Tests"
Cohesion: 0.02
Nodes (146): ADD_DECL, array_element_write_owned_rhs_requires_move(), array_element_write_typechecks(), array_in_box_and_result_and_ref_param(), array_index_read_type(), array_literal_annotated_empty_ok(), array_literal_elements_are_consuming_positions(), array_literal_nested_empty_with_annotation_ok() (+138 more)

### Community 2 - "Typeck Array Errors"
Cohesion: 0.02
Nodes (172): array_index_not_int(), array_literal_element_uniformity(), array_literal_unannotated_empty_is_error(), async_boundary_error_messages_are_actionable(), async_const_global_field_write_is_error(), async_deref_global_write_uses_existing_error(), async_error_does_not_poison_later_sync_functions(), async_global_field_write_is_error() (+164 more)

### Community 3 - "Resolver Destructuring Tests"
Cohesion: 0.02
Nodes (147): async_result_return_maps_to_internal_result(), cross_enum_variant_name_reuse_is_allowed_but_first_enum_wins_bare(), destructure_all_prebound_is_assignment(), destructure_binds_fresh_names(), destructure_in_loop_assigns_outer_bindings(), destructure_in_nested_block_binds_fresh_names(), enum_ctor_call_resolves_with_payload_arity(), enum_ctor_path_resolves_same_module() (+139 more)

### Community 4 - "Parser AST Expr Nodes"
Cohesion: 0.05
Nodes (70): BaseType, Bool, Float, Int, String, Unit, Expr, Add (+62 more)

### Community 5 - "HIR Expression Nodes"
Cohesion: 0.03
Nodes (110): BlockHir, ChooseArmHir, ConstDeclHir, DeclHir, Const, Func, Var, EnumDeclHir (+102 more)

### Community 6 - "Typed HIR Type Nodes"
Cohesion: 0.04
Nodes (98): collect_result_side_payloads(), collect_variant_rows(), CoverageRow, enum_group_covers(), EnumEntry, EnumVariantEntry, expand_row(), FieldPlace (+90 more)

### Community 7 - "Type Inference Engine"
Cohesion: 0.08
Nodes (15): collect_named_type_refs(), collect_pattern_bindings(), collect_pattern_bindings_into(), EnumTable, RawEnumVariants, StructEntry, tuple_type_name(), TypeChecker (+7 more)

### Community 8 - "Flint Build & Manifest"
Cohesion: 0.05
Nodes (86): build_project(), BuildError, collect_fln(), load_manifest(), push(), push_entry(), push_plain(), render_compile_error() (+78 more)

### Community 9 - "Parser AST Declarations"
Cohesion: 0.04
Nodes (77): Span, .SYNTHETIC, Block, chain_atom(), ChooseArm, ConstDecl, CurriedBody, CurriedParam (+69 more)

### Community 10 - "Typeck Error Kinds"
Cohesion: 0.02
Nodes (92): TypeckErrorKind, ArgTypeMismatch, ArityMismatch, ArityMismatchInPattern, ArrayTypeMismatch, AssignToMoved, AssignTypeMismatch, AsyncGlobalWrite (+84 more)

### Community 11 - "Bytecode Opcodes"
Cohesion: 0.02
Nodes (87): Opcode, AddrOf, AllocBox, ArrGet, ArrLen, ArrNew, ArrSetGlobal, ArrSetLocal (+79 more)

### Community 12 - "VM Async & Channel Tests"
Cohesion: 0.04
Nodes (74): a_failing_task_re_raises_at_the_join(), a_sync_sleep_does_not_leak_a_deadline_into_a_later_async_suspend(), all_tasks_blocked_on_channels_is_channel_deadlock(), async_fn_call_returns_a_future_and_await_unwraps_it(), async_run_joins_multiple_roots_to_completion(), await_chains_nested_async_calls(), await_involving_locals_survives_the_drive(), await_of_async_body_that_calls_run_completes() (+66 more)

### Community 13 - "MIR Instruction Kinds"
Cohesion: 0.02
Nodes (85): MirInstrKind, AddrOf, AllocBox, ArrGet, ArrLen, ArrNew, ArrSetGlobal, ArrSetLocal (+77 more)

### Community 14 - "Lexer Token Kinds"
Cohesion: 0.02
Nodes (79): TokenKind, Addr, And, Arrow, As, Assign, Async, Await (+71 more)

### Community 15 - "Parser ASI Tests"
Cohesion: 0.02
Nodes (84): arrow_chain_in_func_param_type_is_flag_off_error(), asi_block_expr_stmt_needs_leading_semi(), asi_double_semicolon_rejected(), asi_else_after_terminated_if_rejected(), asi_same_line_juxtaposition_rejected(), async_keywords_are_not_identifiers(), async_requires_func(), duplicate_body_param_is_rejected() (+76 more)

### Community 16 - "Fleenup Installer"
Cohesion: 0.06
Nodes (71): check_std_version(), check_std_version_fails_on_mismatch_and_missing(), check_std_version_passes_on_match(), checked_version(), commit_staging(), compat_link_create_replaces_stale_entry_and_is_idempotent(), compat_link_is_relative_and_std_version_reads_through_it(), compat_std_link_at() (+63 more)

### Community 17 - "Lowering Tests"
Cohesion: 0.07
Nodes (74): find_func(), flat(), lower_addr_of_global_sets_flag_bit(), lower_addr_of_local_emits_addr_of(), lower_and_or_short_circuit(), lower_array_literal_in_global_init(), lower_async_fn_begins_with_asyncstart(), lower_binding_and_assign_slots() (+66 more)

### Community 18 - "Website Std Reference"
Cohesion: 0.06
Nodes (44): @astrojs/starlight, activeModule, headLinks, modData, headLinks, modData, headLinks, modData (+36 more)

### Community 19 - "Lexer Escape Handling"
Cohesion: 0.05
Nodes (67): assert_invalid_u(), crlf_is_single_newline(), dollar_elsewhere_is_an_ordinary_character(), dollar_escape_produces_literal_dollar(), error_backslash_at_eof_unchanged(), error_invalid_char(), error_invalid_escape(), error_newline_inside_interpolation_is_unterminated_string() (+59 more)

### Community 20 - "VM Array & Opcode Tests"
Cohesion: 0.10
Nodes (69): add1(), arr_deep_clone_independence(), arr_get_negative_index_is_out_of_range(), arr_len_of_new_array(), arr_new_get_set_execution(), async_opcode_module(), await_on_a_non_future_is_future_expected(), builtin_call_module() (+61 more)

### Community 21 - "Wasm Playground Entry"
Cohesion: 0.05
Nodes (32): diag_for_stage(), Diagnostic, diags_for_stage(), err_output(), fleen_compiler::lexer::LexError, fleen_compiler::lower::LowerError, fleen_compiler::parser::ParseError, fleen_compiler::resolver::error::ResolveError (+24 more)

### Community 22 - "Resolver Expression Pass"
Cohesion: 0.10
Nodes (13): DestructureMode, Assign, Bind, AssignTarget, Deref, DerefPtr, Field, Ident (+5 more)

### Community 23 - "Typed HIR Expr Nodes"
Cohesion: 0.03
Nodes (64): ResultCtor, Err, Ok, TypedExprHir, Add, Addr, And, ArrayLit (+56 more)

### Community 24 - "Ownership Checker"
Cohesion: 0.08
Nodes (30): BindingId, Hir, TypeckError, bind_ctor_params(), typeck(), typeck_with_features(), check_ownership(), collect_global_ids() (+22 more)

### Community 25 - "Bytecode Stack Verifier"
Cohesion: 0.07
Nodes (54): Func, analyze(), propagate(), call_value_argc(), const_index(), decode(), Decoded, enum_new_payload_count() (+46 more)

### Community 26 - "Verifier Address Tests"
Cohesion: 0.04
Nodes (48): addr_of_global_out_of_range_rejected(), addr_of_global_verifies(), addr_of_local_slot_out_of_range_rejected(), ALLOC_BOX, ARR_GET, ARR_LEN, ARR_NEW, ARR_SET_GLOBAL (+40 more)

### Community 27 - "VM Call Frame Tests"
Cohesion: 0.07
Nodes (54): FuncId, add3(), arr_get_through_result_payload_reads_nested_map(), borrow_out_of_range_is_defensive(), call_and_return(), call_path_error_picks_the_call_entry_not_the_next_instruction(), callvalue_total_must_equal_callee_params(), chained_partial_apply_extends_captures() (+46 more)

### Community 28 - "Fleenup Toolchain Resolver"
Cohesion: 0.09
Nodes (41): report_error(), temp_root(), find_pin_file(), find_pin_walks_up_from_nested_cwd(), installed_versions(), installed_versions_filters_staging_and_sorts(), list_lines(), list_lines_mark_both_sources() (+33 more)

### Community 29 - "VM CLI Driver"
Cohesion: 0.06
Nodes (35): main(), usage(), Cli, render_runtime_error_colored(), Cli, collect_fln_files(), load_module(), load_project() (+27 more)

### Community 30 - "Std Module Resolver"
Cohesion: 0.09
Nodes (29): COMPILER_VERSION, diagnose_works(), embedded_always_available(), embedded_used_when_no_overrides(), ENV_LOCK, EnvGuard, FLINT_HOME, flint_home_std_used_when_env_var_absent() (+21 more)

### Community 31 - "ASI Boundary Rules"
Cohesion: 0.10
Nodes (49): array_literal_continues_binding_across_lines(), array_literal_statement_after_explicit_semi(), blank_lines_collapse(), Boundary, boundary(), Drop, InsertSemi, break_before_rbrace_inserts_nothing() (+41 more)

### Community 32 - "Flint CLI Tests"
Cohesion: 0.10
Nodes (38): BIN, help_exits_zero_and_lists_flags(), missing_file_exits_2(), no_color_removes_ansi_on_error(), project_flag_is_accepted_noop(), quiet_suppresses_pass_line(), run(), run_env() (+30 more)

### Community 33 - "VM Runtime Errors"
Cohesion: 0.05
Nodes (42): RuntimeError, RuntimeErrorKind, ArithmeticOverflow, ArithTypeMismatch, BadJumpTarget, BorrowOutOfRange, CallDepthExceeded, CastOperandNotScalar (+34 more)

### Community 34 - "VM Builtin Dispatch"
Cohesion: 0.11
Nodes (3): reject_deep_fork_unconditional(), Resolved<'s>, Vm

### Community 35 - "Compiler Module Tests"
Cohesion: 0.05
Nodes (11): STD_CRATE_NAME, STD_RESULT_MODULE_NAME, dependency_cannot_import_the_depending_project(), dependency_may_import_std(), dependency_may_use_its_own_private_items(), dependency_module_is_addressable_by_crate_name(), dependency_names_are_mangled_under_their_crate(), dependency_private_items_stay_private() (+3 more)

### Community 36 - "Fleenup CLI"
Cohesion: 0.05
Nodes (20): AppError, Usage, Cli, Commands, Current, Install, List, Pin (+12 more)

### Community 37 - "Fleenup Self Uninstall"
Cohesion: 0.09
Nodes (40): ANCHOR_END, ANCHOR_START, apply_profile_cleanup(), backup_path(), binary_file_name(), BinaryRemoval, Absent, Removed (+32 more)

### Community 38 - "Init Script Tests"
Cohesion: 0.08
Nodes (22): buildInitChecksum(), buildPs1InitChecksum(), buildScriptChecksum(), SCRIPTS_DIR, WEBSITE_DIR, expectedTarget(), assertChecksumSidecar(), sha256() (+14 more)

### Community 39 - "Compiler Public API"
Cohesion: 0.11
Nodes (26): Bytecode, compile(), compile_pre_parsed(), CompileError, Codegen, Lex, Lower, Parse (+18 more)

### Community 40 - "Typeck Integration Tests"
Cohesion: 0.09
Nodes (32): binding_head_does_not_cover_other_arms_tuples(), cast_enum_to_string_is_rejected(), complementary_zero_payload_arms_are_exhaustive(), cross_position_pattern_gap_is_rejected(), enum_constructor_payload_type_mismatch_is_rejected(), enum_constructor_payload_variant_used_bare_is_arity_error(), enum_constructor_types_against_the_declaration(), eq_on_enum_values_is_rejected() (+24 more)

### Community 41 - "Verifier Stack Tests"
Cohesion: 0.11
Nodes (40): alloc_box_needs_a_value(), alloc_box_replaces_the_top_value_net_zero(), call_stack_effect(), clone_global_index_out_of_range(), const_index_out_of_range(), const_int_body(), deref_box_needs_a_box_on_the_stack(), deref_box_reads_the_pointee_and_keeps_the_box() (+32 more)

### Community 42 - "Website Dependencies"
Cohesion: 0.06
Nodes (40): astro, @astrojs/check, @astrojs/markdown-remark, lighthouse, playwright-core, sharp, typescript, dependencies (+32 more)

### Community 43 - "VM Map Values"
Cohesion: 0.07
Nodes (26): MapCell, MapKey, Value, Arr, Bool, Boxed, Cell, Channel (+18 more)

### Community 44 - "Bytecode Constants"
Cohesion: 0.08
Nodes (30): Const, Float, Int, Str, ConstId, EnumDefMeta, EnumVariantDefMeta, Global (+22 more)

### Community 45 - "Lowering Stack Tests"
Cohesion: 0.10
Nodes (34): assert_payload_store_pairs(), assert_stack_depths_consistent(), count_kind(), lower_addr_of_array_element_is_unsupported_for_now(), lower_addr_of_box_interior_is_unsupported_for_now(), lower_addr_of_field_is_unsupported_for_now(), lower_enum_choose_or_pattern_arm_lowers(), lower_enum_choose_type_guard_arm_lowers() (+26 more)

### Community 46 - "Static Output Tests"
Cohesion: 0.06
Nodes (34): jobs, name, on, pull_request, push, branches, assertNoHorizontalScrollAt375(), cdpSession() (+26 more)

### Community 47 - "Fleenup Update"
Cohesion: 0.11
Nodes (31): TargetEntry, FleenupHome, resolve_falls_back_to_home_then_user_profile(), resolve_prefers_fleenup_home_env(), current_manager_version(), download_via_curl(), find_manager_binary(), find_manager_binary_locates_fleenup_inside_tree() (+23 more)

### Community 48 - "Lowering Enum Payloads"
Cohesion: 0.19
Nodes (9): Alt, check_destructure_targets(), FnBodyCx<'a>, Location, Global, Local, LowerError, strip_type_guard() (+1 more)

### Community 49 - "Resolver Scopes"
Cohesion: 0.09
Nodes (14): Binding, BindingKind, Builtin, Const, Function, Parameter, Variable, Scope (+6 more)

### Community 50 - "Website Example Detail"
Cohesion: 0.07
Nodes (17): CrossModuleSnippet, E2eRef, Example, { example: e, locale = 'en' }, ExpectedOutput, ProjectFile, Props, { example: e, locale = 'en' } (+9 more)

### Community 51 - "VM Diagnostics"
Cohesion: 0.11
Nodes (32): color_enabled(), color_enabled_honors_no_color_flag(), colorize(), colorize_only_marks_when_enabled(), line_col(), line_col_counts_chars_not_bytes(), locate(), locate_returns_line_text() (+24 more)

### Community 52 - "Fleenup Shim"
Cohesion: 0.12
Nodes (27): PIN_FILE_NAME, argv0_accepts_names_paths_and_extensions(), build_command(), build_command_injects_std_path_and_forwards_args(), create_shim_entries(), create_shim_entries_links_all_four_tools(), ctx_settings_dir(), dispatch() (+19 more)

### Community 53 - "Fleenup Settings"
Cohesion: 0.12
Nodes (21): escape_toml_string(), load_missing_file_returns_empty_settings(), load_reads_default_from_file(), parse_default_version(), parse_ignores_comments_and_blank_lines(), parse_ignores_unknown_key(), parse_kv(), parse_quoted_string() (+13 more)

### Community 54 - "Website Internals Build"
Cohesion: 0.14
Nodes (26): buildDecisions(), decisionsInPlan(), githubAnchor(), ROOT, readUtf8(), buildInternals(), extractBytecodeVersionTable(), extractPhasesTable() (+18 more)

### Community 55 - "Website Docs Build"
Cohesion: 0.14
Nodes (32): assertVersionChapters(), bannerText(), brokenCrossLinks(), canonicalHead(), canonicalUrl(), chapterFiles(), cleanGenerated(), docsPath() (+24 more)

### Community 56 - "Codegen Flnc Tests"
Cohesion: 0.14
Nodes (24): decode_field_tag(), FlncError, from_bytes(), R<'a>, to_bytes(), array_program_flnc_round_trip(), compile_full(), enum_defs_append_only_keeps_v5_bytes_identical() (+16 more)

### Community 57 - "Codegen Opcode Tests"
Cohesion: 0.14
Nodes (31): codegen(), all_instructions_encode_with_expected_opcode_and_width(), backward_jump_offsets_resolve(), bad_jump_target_is_error(), builtin_keeps_placeholder_body(), builtin_span_map_stays_empty(), call_with_overflowing_func_id_is_error(), chan_close_and_select_encode_operands_and_lift_to_v10() (+23 more)

### Community 58 - "Codegen Array Tests"
Cohesion: 0.08
Nodes (18): array_u16_operand_round_trips_le(), compile_full_flagged(), FLAG_OFF_V7_EXPECTED_HEX, flag_on_without_partials_stays_v7(), flnc_accepts_v1_modules(), flnc_rejects_bad_version(), flnc_rejects_out_of_range_indices(), flnc_rejects_truncated_input() (+10 more)

### Community 59 - "Website Releases Build"
Cohesion: 0.10
Nodes (25): buildReleases(), buildReleasesIndex(), countArtifacts(), demoteHeadings(), readReleaseMeta(), readReleaseVersions(), readRepoUrl(), readUtf8() (+17 more)

### Community 60 - "Resolver Module Table"
Cohesion: 0.17
Nodes (21): build_module_table(), build_module_table_detects_cycle(), build_module_table_rejects_missing_module(), compute_import_cycles(), crate_dependency_graph(), crate_module_path(), crate_of_file(), crate_of_file_uses_longest_source_prefix() (+13 more)

### Community 61 - "Website Release Detail"
Cohesion: 0.10
Nodes (13): Props, Release, { release: r, locale = 'en' }, ld, Props, Release, { release: r, locale = 'en' }, { locale = 'en' } (+5 more)

### Community 62 - "Website Std Build"
Cohesion: 0.11
Nodes (25): buildStd(), changelogEntries(), commentBlockAbove(), firstMentionVersion(), INLINE_EXPORTS, MODULE_FILES, MODULES, parseEnumLine() (+17 more)

### Community 63 - "Lowering Control Flow"
Cohesion: 0.15
Nodes (10): FnBuilder, UNKNOWN, BlockId, MirBlock, Terminator, Jump, JumpIfFalse, JumpIfTrue (+2 more)

### Community 64 - "Lowering Inline Iterators"
Cohesion: 0.14
Nodes (21): arr_len_u16(), choose_arm_span(), dup_kind(), emit_leaf_test(), enum_payload_ty(), EnumScr, fail_cleanup_block(), FailEdge (+13 more)

### Community 65 - "Resolver Error Kinds"
Cohesion: 0.08
Nodes (23): ResolveError, ResolveErrorKind, AddrOfImmutable, AddrOfInvalidPlace, AddrOfRefParam, AssignToImmutable, AssignToRefParam, BodyWithoutSignature (+15 more)

### Community 66 - "Typeck Builtins"
Cohesion: 0.16
Nodes (26): BuiltinLowering, InlineIter, Intrinsic, MakeRange, BuiltinParam, Fixed, Schematic, Variadic (+18 more)

### Community 67 - "VM Async & Channels"
Cohesion: 0.13
Nodes (4): FutureFrame, ChannelInner, channel_is_recv_ready(), SelectWaiter

### Community 68 - "Lexer Errors"
Cohesion: 0.12
Nodes (11): LexError, LexErrorKind, FloatOverflow, IntOverflow, InvalidChar, InvalidEscape, InvalidNumber, UnclosedInterpolation (+3 more)

### Community 69 - "Website Download Build"
Cohesion: 0.16
Nodes (17): buildDownload(), downloadCommandFor(), humanSize(), readRepoUrl(), readVersionFacts(), releaseVersions(), ROOT, SCRIPTS_DIR (+9 more)

### Community 70 - "Verifier Select Tests"
Cohesion: 0.12
Nodes (23): compiled_ptr_program_verifies(), dt07_chan_close_and_select_rejected_in_v1_to_v9_modules(), dt07_compile_close_and_select_sources_verify_end_to_end(), enum_new_depth_tracks_the_variant_payload_count(), enum_new_payload_count_mismatch_is_rejected(), enum_new_stack_effect_is_computed_from_enum_defs(), enum_opcodes_rejected_below_v6(), forged_enum_new_id_is_rejected() (+15 more)

### Community 71 - "VM End-to-End Tests"
Cohesion: 0.21
Nodes (22): compiled_bytecode_roundtrip_prints_expected_output(), corrupt_bytecode_is_rejected(), e2e_dir(), fln_files(), invalid_programs_fail_with_expected_error(), missing_input_file_exits_2(), normalize_lf(), project_curry_import_cross_module_runs() (+14 more)

### Community 72 - "Source Map"
Cohesion: 0.20
Nodes (12): add_file_assigns_contiguous_ids_from_zero(), columns_count_chars_and_skip_cr_per_file(), cr_is_invisible_in_rendered_block(), line_col_per_file(), multiline_span_caret_stops_at_first_line(), out_of_range_and_mid_char_offsets_clamp(), out_of_range_span_renders_one_caret(), render_location_names_the_file_per_span() (+4 more)

### Community 73 - "Verifier Array Tests"
Cohesion: 0.15
Nodes (16): arr_get_needs_two_values(), arr_get_pop_form_balances(), arr_len_keeps_array_and_pushes_int(), arr_len_needs_an_array(), arr_new_depth_matches_operand(), arr_set_global_gid_out_of_range(), arr_set_local_pops_two(), arr_set_local_slot_out_of_range() (+8 more)

### Community 74 - "Windows Init Script"
Cohesion: 0.19
Nodes (22): Fail(), Fail-Usage(), Get-PathParts(), Get-Prop(), Get-ShimEntryPaths(), Get-WindowsArch(), Invoke-Download(), Invoke-Main() (+14 more)

### Community 75 - "Website Grammar Build"
Cohesion: 0.15
Nodes (21): altPattern(), buildGrammar(), classify(), CONSTANT_KW, CONTROL_FLOW, crossCheckIsKeyword(), DECLARATION, DEFAULT_OUT (+13 more)

### Community 76 - "Bytecode Encoder"
Cohesion: 0.20
Nodes (10): SpanEntry, CodegenError, encode_func(), EncodedFunc, Encoder, fid_u16(), id_u16(), instr_size() (+2 more)

### Community 77 - "VM Value Kinds"
Cohesion: 0.09
Nodes (20): PayloadKind, Arr, Bool, Boxed, Cell, Channel, Enum, Float (+12 more)

### Community 78 - "VM Call Frames"
Cohesion: 0.11
Nodes (18): CallFrame, FutureState, Resumable, deep_fork_kind(), DeepFork, Channel, Future, Ptr (+10 more)

### Community 79 - "Curry End-to-End Tests"
Cohesion: 0.21
Nodes (18): collect_fln(), compile_and_run_project(), compile_project(), e2e_curry_demo(), e2e_curry_invalid(), e2e_dir(), e2e_partial_flow(), e2e_project_curry_flagoff_import() (+10 more)

### Community 80 - "Lighthouse Audit"
Cohesion: 0.10
Nodes (11): DIST, MIME, WEBSITE, CHROME, chromeProc, DIST, MIME, PAGES (+3 more)

### Community 81 - "Website Examples Build"
Cohesion: 0.20
Nodes (20): buildExamples(), buildFileExample(), buildFileTree(), buildProjectExample(), walk(), detectE2e(), firstLineSummary(), firstParagraph() (+12 more)

### Community 82 - "Parser Error Kinds"
Cohesion: 0.10
Nodes (16): ParseErrorKind, DuplicateFeature, DuplicateParam, Expected, ExpectedFieldColon, ExpectedSemiOrNewStmt, FeatureDirectiveMisplaced, FuncFormForbiddenInCurryFile (+8 more)

### Community 83 - "Website Homepage Build"
Cohesion: 0.20
Nodes (18): buildHomepage(), dedent(), extractFencedBlock(), extractFunc(), extractHighlights(), readJson(), readMeta(), readRepoUrl() (+10 more)

### Community 84 - "Bytecode Field Tags"
Cohesion: 0.11
Nodes (17): FieldTypeTag, Array, Bool, Box, Enum, Float, Func, Int (+9 more)

### Community 85 - "Lexer Core"
Cohesion: 0.25
Nodes (6): Lexer<'a>, simple_escape(), StringPart, Expr, Lit, Token

### Community 86 - "Lowering Slots"
Cohesion: 0.20
Nodes (9): FnBodyCx, LoopEdges, lower(), LowerCtx, allocate_slots(), collect_block(), collect_expr(), collect_pattern_slots() (+1 more)

### Community 87 - "Async Executor"
Cohesion: 0.20
Nodes (6): parked(), promote_timers_moves_every_due_task_to_ready(), promote_timers_orders_by_deadline_not_insertion_order(), Scheduler, Task, mono_ms()

### Community 88 - "VM Value Formatting"
Cohesion: 0.16
Nodes (11): bool_false(), bool_true(), float_fractional(), float_negative(), float_whole(), fmt_scalar(), int_negative(), int_positive() (+3 more)

### Community 89 - "Shell Init Script"
Cohesion: 0.23
Nodes (18): cleanup(), detect_target(), die(), is_version(), json_str_field(), main(), manager_entry(), msg() (+10 more)

### Community 90 - "VM Legacy Fixture Tests"
Cohesion: 0.11
Nodes (18): Module, v2_module_fixture(), function_name(), division_by_zero(), enum_eq_is_defensively_rejected(), enum_is_on_non_enum_value_is_defensively_rejected(), enum_new_forged_enum_id_is_defensively_rejected(), enum_new_forged_variant_id_is_defensively_rejected() (+10 more)

### Community 91 - "Site Workflow"
Cohesion: 0.11
Nodes (18): runs-on, steps, timeout-minutes, GH_TOKEN, build, env, name, run (+10 more)

### Community 92 - "Lowering Jump Tests"
Cohesion: 0.18
Nodes (17): Mir, MirFunc, assert_all_jumps_known(), assert_consistent_stack_depths(), assert_shared_fallback_block(), block_pos(), dt06_channel_close_loads_handle_read_only_and_passes_static_unit_flag(), dt06_select_as_statement_and_nested_if_bodies_stay_stack_balanced() (+9 more)

### Community 94 - "Bytecode Compat Tests"
Cohesion: 0.27
Nodes (15): from_bytes_rejects_truncated_populated_struct_defs_table(), push_u16(), push_u32(), regenerate_fixtures(), repo_path(), run_flnc(), v2_fixture_bytes(), v2_fixture_is_committed_byte_identical() (+7 more)

### Community 95 - "Playground Build"
Cohesion: 0.13
Nodes (11): cargoToml, fleenGrammarPath, REPO_ROOT, repoMatch, repoUrl, buildPlaygroundWasm(), CRATE, OUT_DIR (+3 more)

### Community 96 - "Lexer File Spans"
Cohesion: 0.18
Nodes (11): interp_part_tokens_carry_the_file_id(), lex_error_span_carries_the_file_id(), spans_carry_the_lexed_file_id(), tokenize_in_file(), t06_partial_apply_operand_overflow_is_a_lower_error(), u06_global_box_deref_assign_is_rejected(), parse(), FileId (+3 more)

### Community 97 - "Lowering For-Desugar Tests"
Cohesion: 0.34
Nodes (14): kinds_of(), lower_for_array_desugar_instruction_by_instruction(), lower_for_range_desugar_uses_range_bounds_once(), lower_inline_iter_args_evaluated_once(), lower_inline_iter_filter_emits_conditional_push(), lower_inline_iter_fold_uses_accumulator_slot(), lower_inline_iter_head_reenters_only_via_back_edge(), lower_inline_iter_map_emits_call_and_push() (+6 more)

### Community 98 - "Enum Probe Tests"
Cohesion: 0.21
Nodes (12): compile_sources(), cross_module_enum_variant_resolves(), cross_module_private_enum_is_rejected(), duplicate_enum_and_struct_name_is_rejected(), enum_pattern_in_choose_is_still_parser_rejected(), enum_payload_bare_types_resolve(), error_text(), same_module_enum_variant_resolves() (+4 more)

### Community 99 - "Website Search"
Cohesion: 0.14
Nodes (5): dataAttributes, pagefindTranslations, SiteSearch, closeModal(), onClick()

### Community 100 - "Typeck Map Tests"
Cohesion: 0.14
Nodes (13): is_owned_exhaustive(), last_binding_ty(), map_contains_walks_key_and_value(), map_is_never_inferred_from_an_int_literal(), map_is_owned_for_every_element(), map_literal_infers_a_copy_tuple_value(), map_literal_infers_key_and_value_from_first_entry(), map_ty() (+5 more)

### Community 101 - "VM Async Fixture Tests"
Cohesion: 0.16
Nodes (14): async_fixture(), async_host_func(), async_worker_func(), cold_frame_starts_at_pc_zero_with_padded_locals(), drive_frames(), nested_future_survives_an_outer_snapshot(), resume_counts_toward_the_call_depth_limit(), resume_pc_beyond_the_code_is_caught_by_the_dispatch() (+6 more)

### Community 102 - "Release Workflow Steps"
Cohesion: 0.29
Nodes (14): steps, steps, steps, steps, name, run, shell, uses (+6 more)

### Community 103 - "Playground Worker Script"
Cohesion: 0.32
Nodes (13): enqueue(), ensureWorker(), failResult(), finishCurrent(), initAll(), newWorker(), renderDiagnostics(), runSource() (+5 more)

### Community 104 - "Website Internals Page"
Cohesion: 0.19
Nodes (7): page, relatedPages, sectionHtml, descriptions, titles, descriptions, titles

### Community 105 - "Lowering Inline Iter Calls"
Cohesion: 0.19
Nodes (6): InlineIterKind, Filter, Fold, FoldR, Map, Take

### Community 106 - "Parser Arrow Chain Tests"
Cohesion: 0.15
Nodes (12): arrow_chain_right_associates_and_flattens(), curried_sig_type(), future_return_type_chains(), grouped_arrow_param_stays_nested(), grouped_zero_param_return_stays_nested(), legacy_sugar_merges_function_typed_return_only_in_flag_on_files(), single_arrow_type_canonicalizes(), three_deep_arrow_chain_flattens() (+4 more)

### Community 107 - "CI Workflow Steps"
Cohesion: 0.27
Nodes (13): steps, steps, steps, steps, if, name, run, shell (+5 more)

### Community 108 - "Self Uninstall Tests"
Cohesion: 0.29
Nodes (9): tool_file_name(), ANCHOR_END, ANCHOR_START, bin_name(), cli_self_uninstall_rejects_a_corrupt_anchor_without_deleting_the_manager(), cli_self_uninstall_removes_anchor_and_backs_up_profile(), shim_name(), uninstall() (+1 more)

### Community 109 - "VM Box Tests"
Cohesion: 0.17
Nodes (12): box_alloc_and_deref_roundtrip(), box_deref_read_leaves_box_on_stack(), eq_compares_box_pointees(), eq_ok_vs_err_is_false(), is_err_classifies_variants(), nested_box_deref_reads_through(), store_deref_box_consumes_its_box_operand(), unsupported_version_has_no_location() (+4 more)

### Community 110 - "Fleenup Library"
Cohesion: 0.23
Nodes (6): main(), run(), color_enabled(), color_enabled_honors_no_color_env(), color_enabled_honors_no_color_flag(), color_enabled_with()

### Community 111 - "CI Jobs"
Cohesion: 0.18
Nodes (12): runs-on, strategy, name, runs-on, strategy, timeout-minutes, jobs, check (+4 more)

### Community 112 - "Flnc File Format"
Cohesion: 0.18
Nodes (4): MAGIC, R, READ_VERSIONS, W

### Community 113 - "Typeck Partial Tests"
Cohesion: 0.31
Nodes (11): async_partial_keeps_the_future_at_the_final_call(), binding_init(), compile_ok_flagged(), degenerate_zero_arg_partial_yields_the_function_itself(), full_call_type_and_marker_unchanged_under_flag(), genuine_function_value_statement_stays_legal(), partial_flows_into_a_higher_order_parameter_and_is_called_there(), partial_of_fixed_builtin_is_the_remaining_function() (+3 more)

### Community 114 - "CI Triggers"
Cohesion: 0.18
Nodes (8): name, on, pull_request, push, branches, tags, check-smoke-targets.sh script, validate-meta.sh script

### Community 115 - "Release Build Matrix"
Cohesion: 0.18
Nodes (11): needs, runs-on, timeout-minutes, needs, runs-on, timeout-minutes, jobs, build-macos-arm (+3 more)

### Community 116 - "Website Download Page"
Cohesion: 0.24
Nodes (4): { locale = 'en' }, Props, stdSteps, collections

### Community 117 - "MIR Enum Definitions"
Cohesion: 0.33
Nodes (7): MirEnumDef, MirEnumVariantDef, MirGlobal, MirInstr, MirStructDef, emit_partial_capture_args(), partial_apply_instr()

### Community 118 - "Lowering Error Kinds"
Cohesion: 0.20
Nodes (10): LowerErrorKind, ComplexGlobalInit, GlobalBoxDerefAssign, IndirectCallInGlobalInit, InterpConcatMissing, InvalidOperand, PartialArityOverflow, RefArgInGlobalInit (+2 more)

### Community 119 - "Resolver Export Defs"
Cohesion: 0.27
Nodes (8): ExportDef, ExportKind, Const, Enum, Func, Global, Struct, exports_of_ast()

### Community 120 - "Release Workflow Triggers"
Cohesion: 0.20
Nodes (8): name, on, push, workflow_dispatch, permissions, contents, tags, package-release.sh script

### Community 121 - "Website Playground Page"
Cohesion: 0.20
Nodes (6): { locale = 'en' }, P2_PRESETS, Props, snippets, Props, { source, runLabel, runningLabel, outputLabel }

### Community 122 - "Resolver Ref Tests"
Cohesion: 0.22
Nodes (9): param_enum_duplicate_type_param_is_error(), param_type_param_not_in_binding_scope(), resolve_err_kinds(), resolve_ref_global_var_rejected(), resolve_ref_local_var_rejected(), resolve_ref_param_nested_rejected(), resolve_ref_param_pattern_shadow_rejected(), resolve_ref_param_rebind_rejected() (+1 more)

### Community 123 - "Verifier Tuple Tests"
Cohesion: 0.25
Nodes (9): tuple_get_index_is_not_a_verify_operand(), tuple_get_stack_shape_is_checked(), tuple_is_and_payload_stack_shapes_are_checked(), tuple_new_arity_below_two_is_rejected(), tuple_new_verifies_in_a_v10_module(), tuple_opcodes_rejected_below_v10(), v10_module_is_accepted_by_the_reader(), v10_tuple_main_code() (+1 more)

### Community 124 - "Typeck Partial Errors"
Cohesion: 0.25
Nodes (8): compile_err_flagged(), discarded_partial_error_renders_the_arrow_spelling(), discarded_partial_is_an_error(), owned_arg_without_move_still_rejected_for_a_partial(), partial_of_ptr_param_function_is_rejected(), partial_of_ref_param_function_is_rejected(), partial_of_trusted_function_is_rejected(), too_many_args_stays_arity_mismatch_under_flag()

### Community 125 - "Verifier Channel Tests"
Cohesion: 0.25
Nodes (7): v4_async_single_op(), v4_channel_min_depths_are_enforced(), v4_channel_module(), v4_channel_opcode_in_v3_module_rejected(), v4_channel_stack_effects_verify(), v4_poll_stack_effect_verifies(), v4_suspend_stack_effect_verifies()

### Community 126 - "Lowering Destructure Tests"
Cohesion: 0.33
Nodes (7): lower_choose_tuple_pattern_binds_each_position(), lower_destructure_assignment_nested_writes_the_pre_bound_slots(), lower_destructure_assignment_writes_the_pre_bound_slots(), lower_destructure_binding_nested_tuple_reads_each_leaf(), referred_blocks(), store_slots(), tuple_get_indices()

### Community 127 - "Release Linker Env"
Cohesion: 0.29
Nodes (7): env, needs, runs-on, timeout-minutes, CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER, CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER, build-linux

### Community 128 - "Lowering Index Tests"
Cohesion: 0.33
Nodes (6): instr_kinds(), lower_array_literal_elements_then_arrnew(), lower_index_read_is_arrget(), lower_index_write_global_shape(), lower_index_write_local_shape(), lower_index_write_owned_rhs_uses_dupdeep()

### Community 129 - "Parser Enum Tests"
Cohesion: 0.33
Nodes (6): parse_enum_decl_named_result_with_two_type_params(), parse_enum_decl_one_type_param(), parse_enum_decl_two_type_params_and_trailing_comma(), parse_enum_pub_with_type_params(), parse_enum_type_param_used_in_variant_payload(), type_param_names()

### Community 130 - "Std Source Embedding"
Cohesion: 0.40
Nodes (5): parse_shipped_std_result_module(), collect_std_files(), files(), files_from_dir(), std_declares_no_enums_outside_result()

### Community 131 - "Release Matrix Targets"
Cohesion: 0.33
Nodes (6): strategy, shortname, target, include, fail-fast, matrix

### Community 132 - "Release Publish Job"
Cohesion: 0.33
Nodes (6): GH_TOKEN, publish, needs, runs-on, steps, env

### Community 133 - "Version Check Script"
Cohesion: 0.47
Nodes (4): read_version(), semver_max(), check-versions.sh script, versions

### Community 135 - "Verifier V10 Select Tests"
Cohesion: 0.40
Nodes (5): dt07_chan_close_and_select_decode_and_verify_in_v10(), dt07_operand_validation_for_chan_close_and_select(), dt07_stack_shape_checks_for_chan_close_and_select(), v10_code(), v10_module()

### Community 136 - "Verifier Map Tests"
Cohesion: 0.50
Nodes (5): new_map_rejected_below_v9(), new_map_stack_underflow_is_rejected(), new_map_verifies_in_a_v9_module(), v9_map_main_code(), v9_map_module()

### Community 137 - "Workspace Manifest"
Cohesion: 0.90
Nodes (5): fleen-compiler, fleen-verify, fleen-vm, fleen-wasm, flint-cli

### Community 138 - "Website TS Config"
Cohesion: 0.40
Nodes (4): astro/tsconfigs/strict, exclude, extends, include

### Community 141 - "CI Init Static Job"
Cohesion: 0.50
Nodes (4): name, runs-on, timeout-minutes, fleenup-init-static

### Community 142 - "CI Init Windows Job"
Cohesion: 0.50
Nodes (4): name, runs-on, timeout-minutes, fleenup-init-windows

### Community 143 - "CI Target Matrix"
Cohesion: 0.50
Nodes (4): os, shortname, target, include

### Community 144 - "CI Version Facts Job"
Cohesion: 0.50
Nodes (4): versions, name, runs-on, timeout-minutes

### Community 145 - "Release Windows Job"
Cohesion: 0.50
Nodes (4): needs, runs-on, timeout-minutes, build-windows

### Community 146 - "Six-Target Smoke Script"
Cohesion: 0.50
Nodes (3): FLEENUP_RELEASES_JSON, PATH, smoke-six-targets.sh script

### Community 149 - "Lowering Continue Tests"
Cohesion: 0.67
Nodes (3): find_for_incr_block(), t04_for_array_continue_targets_index_advance_block(), t04_for_range_continue_targets_index_advance_block()

### Community 150 - "Resolver Param Enum Tests"
Cohesion: 0.67
Nodes (3): param_enum_import_resolves_cross_module(), param_enum_private_cross_module_is_error(), param_enum_table()

## Knowledge Gaps
- **892 isolated node(s):** `Int`, `Float`, `Str`, `Int`, `Float` (+887 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 1624 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **16 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Span` connect `Parser AST Declarations` to `Parser AST Expr Nodes`, `HIR Expression Nodes`, `Typed HIR Type Nodes`, `Type Inference Engine`, `Flint Build & Manifest`, `Typeck Error Kinds`, `Lexer Token Kinds`, `Lexer Escape Handling`, `Resolver Expression Pass`, `Typed HIR Expr Nodes`, `Ownership Checker`, `Typeck Error Type`, `ASI Boundary Rules`, `Compiler Public API`, `Bytecode Constants`, `Lowering Stack Tests`, `Lowering Enum Payloads`, `Resolver Scopes`, `Codegen Array Tests`, `Resolver Module Table`, `Lowering Control Flow`, `Lowering Inline Iterators`, `Resolver Error Kinds`, `Lexer Errors`, `Source Map`, `Bytecode Encoder`, `Parser Error Kinds`, `Lexer Core`, `Lexer File Spans`, `Lowering For-Desugar Tests`, `Lowering Inline Iter Calls`, `MIR Enum Definitions`, `Resolver Export Defs`?**
  _High betweenness centrality (0.299) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `Span` (e.g. with `.record_span()` and `unify()`) actually correct?**
  _`Span` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Int`, `Float`, `Str` to the rest of the system?**
  _892 weakly-connected nodes found - possible missing edges._
- **Should `Parser Arrow & ASI Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.01917742706838833 - nodes in this community are weakly interconnected._
- **Why does `self_update()` connect `Fleenup Update` to `Fleenup Installer`, `Website Dependencies`?**
  _High betweenness centrality (0.190) - this node is a cross-community bridge._
- **Are the 3 inferred relationships involving `parse_str()` (e.g. with `parse_empty_array_literal_parses()` and `parse_empty_map_literal_parses()`) actually correct?**
  _`parse_str()` has 3 INFERRED edges - model-reasoned connections that need verification._
- **Should `Typeck Array & Async Tests` be split into smaller, more focused modules?**
  _Cohesion score 0.02285562421101588 - nodes in this community are weakly interconnected._