# A-T08 实现重难点分析

## 范围（TICKETS.md Board A）

1. **Destructuring 语句 typeck**：`(a, b) = expr;` / `(a, b) = existing;` ——
   resolver 已把 `mode` 分为 `Bind` / `Assign`（A-T06），typeck 需要对每个
   pattern 位置按 tuple 元素类型逐一 `unify`，arity 不符 → `ArityMismatch`。
2. **Refutable pattern 拒绝**：`(Some(a), b) = t;` 或 `(1, a) = t;` 抛
   `NonExhaustiveDestructure`（D11）。
3. **`==` 拒绝** → `EqNotComparable`（D7）。
4. **`as string` 拒绝** → `ToStrUnsupported`（D8），interpolation 同样拒绝
   （`InterpUnsupportedType`，0.0.10 D5）。

## 现状（git 基线：`530be6e` A-T07 已合）

- `typeck/infer.rs:283`、`:326` 的两个 `TypedPatternHir::Tuple` 访问者把 tuple
  模式归为 `Literal/ Wildcard`；因此 choose 臂里的 `(a, b)` 已被 **静默当作通配**
  ——这是一个**隐藏的健全性漏洞**，需要在 A-T08 顺手加 `internal_error!`
  断言。
- `typeck/infer.rs:2310` `StmtHir::Destructure` 分支：先 typeck 值表达式，
  然后报 `UnsupportedFeature { feature: "destructuring bindings (land in
  A-T08)" }` 并 `Err(())`。
- `typeck/infer.rs:3238` `PatternHir::Tuple` 分支：报
  `UnsupportedFeature { feature: "tuple patterns (land in A-T08)" }`。
- D7 / D8 已由 A-T07 pull-forward **落地并带 fixture**（`tuple_eq.fln`、
  `tuple_tostring.fln`）；Interpolation 里的 tuple 已由 0.0.10 既有
  `InterpUnsupportedType` 覆盖。

## A-T08 实现要点

### 1. `NonExhaustiveDestructure`（D11，核心新检查）

- **判定规则**：模式是 tuple ⇒ 每个元素递归判；元素是
  `Ident` ⇒ 通配，irrefutable；元素是 `Literal`/`EnumVariant`/`TypeGuard`
  ⇒ refutable（`TypeGuard` 即使语法 irrefutable，也作为"显式约束"拒绝）；
  元素是 `Enum`/`ResultCtor` ⇒ 只要 variant 有 **任意 payload** 就 refutable
  （无参 payload variant `when None` = 枚举引用，irrefutable）；`Or` ⇒
  任一 alt irrefutable 即可。
- **实现位置**：`typeck/infer.rs` 新增独立自由函数
  `pattern_is_refutable(pat: &PatternHir) -> bool`，在
  `StmtHir::Destructure` 分支首步调用；refutable → `NonExhaustiveDestructure`
  并 `Err(())`。
- **为什么放 typeck 不放 resolver**：TICKETS 明文（"the check A-T06's
  record attributes here"）；resolver 已经声明了 binding，typeck 报错让
  compile total-failure，符合"phases share no mutable state"。

### 2. Destructuring 语句 typeck

- typeck **值表达式** → 得到 `Type::Tuple(elems)` 或 `Type::Error`。
- **tuple 值**：`len(pattern) != len(elems)` → `ArityMismatch`；
  否则递归 `typeck_pattern_inner(elem_pattern, &elem_ty)`，让既有
  Ident-绑定机制登记 `binding_types`（Assign 形式复用既有 slot，
  resolver 已确保 BindingId）。
- **非 tuple 值**：`PatternTypeMismatch { pattern: "tuple", found }`
  （复用 0.0.6 T05 的 enum 模式诊断姿势）。
- **新 TypedStmtHir 节点**：`TypedStmtHir::Destructure { pattern: Box<
  TypedPatternHir>, value: Box<TypedExprHir>, mode: DestructureMode, span }`。
  `mode` 用 `Copy` 类型，避免 resolver→typeck 类型外泄。
- **下游影响（必须同步）**：`lower/slots.rs:98`、`lower/mod.rs:1070`、
  `ownership.rs:243` 各加一个总匹配臂：
  - `lower/slots`：对 Bind 形式的每个新 binding 调 `alloc`（Assign 形式
    的目标 binding 已在上文分配过，跳过）。
  - `lower/mod`：**本 card 不发 opcode**，emit `Unit`——A-T12 接手真实
    lowering；这样 typeck 不再 total-fail，compile 链路保持绿色。
  - `ownership`：walk 值表达式（非产出位置），Bind 形式的每个新 binding
    需要让 `pattern_bindings` 收集到（已递归到 `TypedPatternHir::Tuple`）。
- **`check_discarded_partial` 不适用**：destructuring 不是普通表达式语句。

### 3. `PatternHir::Tuple` 分支

移除 `UnsupportedFeature`，改为递归
`typeck_pattern_inner(elem, &elem_ty)`。arity 不符 → `ArityMismatchInPattern`
（复用 0.0.7 模式）或 `ArityMismatch`；按 ticket 措辞用 `ArityMismatch`
（D11：tuple arity 是模式的一部分，和函数调用 arity 同一规则）。
scrutinee 非 tuple → `PatternTypeMismatch { pattern: "tuple", found }`。

### 4. 顺手加固：`TypedPatternHir::Tuple` 访问者

`infer.rs:283` / `:326` 现在静默当通配；tuple 模式可产生 binding，静默通配
是健全性漏洞。加 `internal_error!("tuple pattern must be expanded by the
destructure/typeck-pattern path before reaching the coverage scan")`。

### 5. D7 / D8 / Interpolation（已落地）

A-T07 pull-forward 已含：`typeck_binary_op` 在 `Tuple` 上返
`EqNotComparable`；`typeck_cast` 在 `Tuple → string` 上返 `ToStrUnsupported`；
`Interp` 既有 0.0.10 的 `InterpUnsupportedType` 覆盖 tuple。**A-T08 无需新
代码**，只需在 ticket 里确认覆盖；fixture `tuple_eq.fln` / `tuple_tostring.fln`
已带 `// expect-typeck:` 指令。

## 注意点

1. **`Type::Error` 值类型早退**：值 typeck 失败时 `unify` 会回退到
   `Type::Error`；必须在该情形下跳过后续 pattern arity/unify 检查，否则会
   级联报错污染诊断。
2. **`BindingId` 一致性**：pattern 里的 `Ident` 已由 resolver 分配
   `binding_id`，typeck **沿用**（不 new），这是 `lookup_type` 能找到它的
   前提；`binding_types.insert(id, ty)` 必须与变量声明同姿势。
3. **Assign 形式的类型覆盖**：D33 让 `(a, b) = existing;` 合法；typeck 对
   Assign 元素**跳过 declare**，只 `unify_assign`（复用既有 helper）；元素
   RHS 不需要 ownership 升级——ownership walk 会处理。
4. **`TypedStmtHir` 新变体的总匹配**：`slots.rs` / `lower/mod.rs` /
   `ownership.rs` 三处 match 都是穷举（Rust `#[deny(warnings)]`），必须同
   commit 补齐；否则编译失败。
5. **`pattern_is_refutable` 的 `TypeGuard` 归类**：ticket 文本未点名；
   D11 说"cannot fail → irrefutable"。`(x: int) = t;` 在 tuple 里语法可
   匹配任意 int，但语义上是显式约束；保守起见按 refutable 拒绝，与 0.0.7
   "guarded arms never count"的 exhaustiveness 姿势一致。
6. **fixture 文件**：ticket 要求 `tests/typeck/invalid/destructure_refutable.fln`
   （A-T13），但 A-T13 是独立卡片；本 card 仍应把最小 fixture 写进
   `tests/typeck/invalid/`（不冲突，A-T13 收尾时复核即可）。
7. **`TypedStmtHir::Destructure` 的 mode**：从 `resolver::hir::DestructureMode`
   re-export 或 `use`，不要新建平行 enum（A-T06 记录第 4 条："typeck still
   matches the node with `..`"——本 card 起开始消费这个字段）。
8. **A-T12 是唯一合法 lowering**：typeck 只负责**通过**合法的
   destructuring；实际 opcode 生成 A-T12。本 card 的 lower/mod 臂 emit
   `Unit`，需明确注释"A-T12 replaces this"以免后来者误认为遗漏。

## 测试计划

- 单元测试：`fleen-compiler/src/typeck/tests.rs` 追加：
  - `destructuring_binds_each_element_to_its_tuple_slot_type`
  - `destructuring_arity_mismatch_is_arity`
  - `destructuring_refutable_enum_pattern_rejected`
  - `destructuring_refutable_literal_pattern_rejected`
  - `destructuring_assign_form_unifies_against_existing_binding`
  - `tuple_pattern_in_choose_is_now_typed`
- fixture：`tests/typeck/invalid/destructure_refutable.fln`
  （`// expect-typeck: NonExhaustiveDestructure`）、
  `tests/typeck/invalid/destructure_arity.fln`、
  `tests/typeck/valid/destructure_tuple.fln`（+ e2e `.expected` 在 A-T14）。
- 全量回归：`cargo test -p fleen-compiler`，确保 A-T05/A-T06 已有
  destructuring 相关 fixture（resolver 层 `destructure_dup` /
  `destructure_mixed`）不因本 card 行为变化而翻车。

## 已知边界（不在 A-T08 范围）

- 真实 opcode lowering（A-T12）。
- `for (k, v)`（A-T16）。
- Tuple 作为 map K/V 的 typeck（A-T09，独立卡片）。
- 深度 `==`（0.1.1）。
