//! Integration tests for the type checker.
//!
//! Every `.fln` file in `tests/typeck/valid/` must typeck successfully,
//! every file in `tests/typeck/invalid/` must fail.

use fleen_compiler::lexer::tokenize;
use fleen_compiler::parser::parse;
use fleen_compiler::resolver::resolve;
use fleen_compiler::typeck::typeck;
use std::fs;
use std::path::Path;

fn typeck_str(
    src: &str,
) -> Result<
    fleen_compiler::typeck::typed_hir::TypedHir,
    Vec<fleen_compiler::typeck::error::TypeckError>,
> {
    let tokens = tokenize(src).expect("lexer should succeed");
    let ast = parse(tokens).expect("parser should succeed");
    let hir = resolve(ast).expect("resolver should succeed");
    typeck(hir)
}

#[test]
fn typeck_valid_files() {
    let valid_dir = Path::new("../tests/typeck/valid");
    assert!(valid_dir.exists(), "missing {}", valid_dir.display());

    let mut checked = 0;
    for entry in fs::read_dir(valid_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "fln") {
            let source = fs::read_to_string(&path).unwrap();
            let result = typeck_str(&source);
            assert!(
                result.is_ok(),
                "Failed to typeck valid file {}: {:?}",
                path.display(),
                result.err()
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no valid test files found");
}

#[test]
fn typeck_invalid_files() {
    let invalid_dir = Path::new("../tests/typeck/invalid");
    assert!(invalid_dir.exists(), "missing {}", invalid_dir.display());

    let mut checked = 0;
    for entry in fs::read_dir(invalid_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "fln") {
            let source = fs::read_to_string(&path).unwrap();
            let errs = match typeck_str(&source) {
                Ok(_) => panic!(
                    "Expected typeck error for invalid file {} but got TypedHir",
                    path.display()
                ),
                Err(errs) => errs,
            };
            for expected in expected_errors(&source, &path) {
                let found = errs
                    .iter()
                    .filter(|e| format!("{:?}", e.kind).starts_with(expected.kind))
                    .count();
                assert!(
                    expected.satisfied_by(found),
                    "Expected {} for {} but got {errs:?}",
                    expected.describe(),
                    path.display()
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 0, "no invalid test files found");
}

/// How many errors one `// expect-typeck:` directive requires.
enum ExpectedCount {
    /// The bare form: at least one error of that kind.
    AtLeastOne,
    /// The `x <N>` form: exactly `N` errors of that kind.
    Exactly(usize),
}

/// One `// expect-typeck:` directive, in source order.
///
/// `// expect-typeck: <Kind>` asserts **at least one** reported error is that
/// `TypeckErrorKind` variant (matched by its `Debug` name, so a kind with
/// fields matches on its prefix). `// expect-typeck: <Kind> x <N>` asserts
/// **exactly N** — for the fixtures that pin a diagnostic count (D16's
/// "more than once per bad `V`"). Every directive must hold; a fixture
/// without one only asserts that typeck fails.
struct ExpectedError<'a> {
    kind: &'a str,
    count: ExpectedCount,
}

impl ExpectedError<'_> {
    fn satisfied_by(&self, found: usize) -> bool {
        self.count.satisfied(found)
    }

    fn describe(&self) -> String {
        format!("{} {}", self.count.describe(), self.kind)
    }
}

fn expected_errors<'a>(source: &'a str, path: &Path) -> Vec<ExpectedError<'a>> {
    source
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("// expect-typeck:")
                .map(str::trim)
                .filter(|directive| !directive.is_empty())
        })
        .map(|directive| match directive.rsplit_once(" x ") {
            Some((kind, count)) => ExpectedError {
                kind,
                count: ExpectedCount::Exactly(count.parse().unwrap_or_else(|_| {
                    panic!(
                        "bad count in `// expect-typeck: {directive}` at {}",
                        path.display()
                    )
                })),
            },
            None => ExpectedError {
                kind: directive,
                count: ExpectedCount::AtLeastOne,
            },
        })
        .collect()
}

impl ExpectedCount {
    fn satisfied(&self, found: usize) -> bool {
        match self {
            ExpectedCount::AtLeastOne => found > 0,
            ExpectedCount::Exactly(n) => found == *n,
        }
    }

    fn describe(&self) -> String {
        match self {
            ExpectedCount::AtLeastOne => String::new(),
            ExpectedCount::Exactly(n) => format!("{n}× "),
        }
    }
}

#[test]
fn enum_constructor_types_against_the_declaration() {
    // 0.0.6 T04: the enum table is live, so a dotted constructor path
    // (`Color.Red`) types to the enum itself; the T03-era
    // `UnsupportedFeature` stub is retired.
    typeck_str("enum Color { Red, Green }\nfunc main(): Color {\n    Color.Red\n}")
        .expect("a zero-payload dotted constructor must type to the enum");
}

#[test]
fn enum_constructor_payload_variant_used_bare_is_arity_error() {
    // 0.0.6 T04 (D3): a payload variant without call parentheses cannot
    // produce a value — the payload form is constructed through a call.
    let errs =
        typeck_str("enum Shape { Point, Circle(float) }\nfunc main(): Shape {\n    Circle\n}")
            .expect_err("a payload variant used bare must be an arity error");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ArityMismatch { .. }
        )),
        "expected ArityMismatch for bare `Circle`, got {errs:?}"
    );
}

#[test]
fn enum_constructor_payload_type_mismatch_is_rejected() {
    // 0.0.6 T04: payload types unify exactly against the declaration.
    let errs =
        typeck_str("enum Shape { Point, Circle(float) }\nfunc main(): Shape {\n    Circle(1)\n}")
            .expect_err("an int payload against a float variant must fail");
    assert!(
        !errs.is_empty(),
        "expected a type error for Circle(1), got none"
    );
}

#[test]
fn recursive_enum_is_rejected_directly() {
    // 0.1.3 C-T06 (D3): an unindirected direct cycle is `RecursiveType`
    // carrying the full path.
    let errs = typeck_str("enum E { A, B(E) }\nfunc main(): int = 0")
        .expect_err("a directly recursive enum must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
        )),
        "expected RecursiveType, got {errs:?}"
    );
}

#[test]
fn recursive_enum_is_rejected_via_array() {
    // 0.1.3 C-T06 (D3): `[T]` is not a D3 indirection — the cycle check
    // still sees through `[T]` nesting.
    let errs = typeck_str("enum E { A, B([E]) }\nfunc main(): int = 0")
        .expect_err("an array-mediated recursive enum must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
        )),
        "expected RecursiveType via [T], got {errs:?}"
    );
}

#[test]
fn recursive_enum_is_allowed_via_box() {
    // 0.1.3 C-T06 (D3): `box` indirection lifts the ban (lifted in 0.1.3).
    typeck_str("enum E { A, B(box<E>) }\nfunc main(): int = 0")
        .expect("a box-mediated recursive enum must typecheck");
}

#[test]
fn c_t06_recursive_generic_list_typechecks_and_is_owned() {
    // 0.1.3 D3 / C-T06: recursion through a type-parameter application
    // (`List<T>`) lifts the ban; a self-containing declaration is owned
    // (non-Copy) and `is_copy` terminates.
    let hir = typeck_str(
        "enum List<T> { Cons(T, List<T>), Nil }\n\
         func first_or(l: List<int>, dflt: int): int = dflt\n\
         func main(): int = 0",
    )
    .expect("D3 parameterized recursion must typecheck");
    let ty = hir.items.iter().find_map(|item| match item {
        fleen_compiler::typeck::typed_hir::TypedHirItem::Decl(
            fleen_compiler::typeck::typed_hir::TypedDeclHir::Func(f),
        ) if f.name == "first_or" => Some(f.params[0].ty.clone()),
        _ => None,
    });
    let ty = ty.expect("first_or signature should survive typeck");
    assert_eq!(ty.name(), "List<int>");
    assert!(!ty.is_copy(), "recursive type must not be Copy");
    assert!(ty.is_owned(), "recursive type is owned");
}

#[test]
fn c_t06_direct_unindirected_enum_recursion_reports_recursive_type() {
    let errs = typeck_str("enum Bad { A(Bad) }\nfunc main(): int = 0")
        .expect_err("bare inline self-recursion must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            &e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { path } if path == "Bad → Bad"
        )),
        "expected RecursiveType with path Bad → Bad, got {errs:?}"
    );
}

#[test]
fn c_t06_recursive_choose_and_box_indirection_typecheck() {
    let src = "\
enum List<T> { Cons(T, List<T>), Nil }
enum BList { ConsB(int, box<BList>), NilB }
struct Node { next: box<Node> }
func sum(l: List<int>): int {
    choose move l {
        when Nil { 0 }
        when Cons(0, rest) { sum(move rest) }
        when Cons(v, Cons(x, rest2)) { v + x + sum(move rest2) }
        when Cons(v, _) { v }
    }
}
func blen(b: BList): int {
    choose move b {
        when NilB { 0 }
        when ConsB(_, tail) { 1 }
    }
}
func main(): int { 0 }";
    typeck_str(src).expect("recursive choose + box indirection must typecheck");
}

#[test]
fn c_t06_box_forward_enum_reference_has_canonical_payloads() {
    // Regression for the pre-C-T06 stub snapshot bug: a `box<C>` field inside
    // an earlier enum used to embed `payloads: []` for `C`, causing a spurious
    // non-exhaustive `choose` and `expected box<C>, found box<C>` mismatch.
    let src = "\
enum A { B(box<C>) }
enum C { X(int), Y }
func f(a: A): int {
    choose move a {
        when B(b) {
            choose deref b {
                when X(n) { n }
                when Y { 0 }
            }
        }
    }
}
func main(): int { 0 }";
    typeck_str(src).expect("forward box enum payload must expose canonical variants");
}

#[test]
fn c_t06_ptr_and_array_unindirected_cycles_stay_rejected() {
    // `ptr` positions are cycle barriers but the storage seal rejects them
    // in both struct fields and enum payloads.
    for src in [
        "struct P { next: ptr<P> }\nfunc main(): int = 0",
        "enum P { Next(ptr<P>) }\nfunc main(): int = 0",
    ] {
        let errs = typeck_str(src).expect_err("ptr field/payload remains non-storable");
        assert!(
            errs.iter().any(|e| matches!(
                e.kind,
                fleen_compiler::typeck::error::TypeckErrorKind::PtrNotStorable
            )),
            "expected PtrNotStorable, got {errs:?}"
        );
    }
    // Array-only cycle is not a D3 indirection.
    let errs = typeck_str("enum E { A, B([E]) }\nfunc main(): int = 0")
        .expect_err("array-only unboxed cycle stays rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
        )),
        "expected RecursiveType for array cycle, got {errs:?}"
    );
}

#[test]
fn c_t06_partial_nested_pattern_on_recursive_payload_is_not_exhaustive() {
    // `Cons(0, Nil)` matches only a one-node list with head 0 — it must NOT
    // be treated as covering all `List<int>` values via an empty back-edge
    // `payloads` vector.
    let src = "\
enum List<T> { Cons(T, List<T>), Nil }
func f(l: List<int>): int {
    choose move l {
        when Nil { 0 }
        when Cons(x, Cons(0, Nil)) { 1 }
    }
}
func main(): int { 0 }";
    let errs = typeck_str(src).expect_err("partial nested pattern must not cover List<int>");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn c_t06_non_exhaustive_recursive_tree_choose_reports_not_exhaustive() {
    // Review finding: an unmatched `Node` variant on a two-self-field
    // recursive enum must not recurse forever in `pattern_rows_cover` when
    // no rows survive a constructor split.
    let src = "\
enum Tree<T> { Node(Tree<T>, Tree<T>), Leaf(T) }
func f(t: Tree<int>): int {
    choose move t {
        when Leaf(x) { x }
    }
}
func main(): int = 0";
    let errs = typeck_str(src).expect_err("missing Node arm must be non-exhaustive");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn c_t06_concrete_type_arg_cycles_are_not_type_param_indirection() {
    // D3's type-param path is `N<T>` with type-parameter arguments — a
    // concrete application `B<int>` does NOT lift bare inline cycles.
    let s1 = "struct A { b: B<int> } struct B<T> { a: A, tag: T }\nfunc main(): int = 0";
    let errs = typeck_str(s1).expect_err("concrete-arg struct cycle must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
        )),
        "expected RecursiveType for concrete-arg struct cycle, got {errs:?}"
    );

    let s2 = "enum A { V(B<int>) } enum B<T> { W(A), U(T) }\nfunc main(): int = 0";
    let errs = typeck_str(s2).expect_err("concrete-arg enum cycle must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
        )),
        "expected RecursiveType for concrete-arg enum cycle, got {errs:?}"
    );
}

#[test]
fn c_t06_mixed_param_and_concrete_cycles_are_rejected() {
    // C-T06 review round 2: dropping the bare-param `B<T>` edge used to hide
    // the concrete return edge `A<int>` (`B<int>` inline-contained `B<int>`).
    let bad_struct = "struct A<T> { b: B<T> }\n\
                      struct B<T> { a: A<int>, tag: T }\n\
                      func f(x: B<int>): B<int> { x.a.b }\n\
                      func main(): int = 0";
    let errs = typeck_str(bad_struct).expect_err("mixed struct param/concrete cycle must fail");
    assert!(
        errs.iter().any(|e| matches!(
            &e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { path } if path.contains('B')
        )),
        "expected RecursiveType for mixed struct cycle, got {errs:?}"
    );

    let bad_enum = "enum A<T> { V(B<T>) }\n\
                    enum B<T> { W(A<int>), U(T) }\n\
                    func main(): int = 0";
    let errs = typeck_str(bad_enum).expect_err("mixed enum param/concrete cycle must fail");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
        )),
        "expected RecursiveType for mixed enum cycle, got {errs:?}"
    );

    // Positive control: a cycle made only of bare type-parameter applications
    // is D3's param-indirection path and still typechecks (and is non-Copy).
    let ok_mutual = "struct MA<T> { b: MB<T> }\n\
                     struct MB<T> { a: MA<T> }\n\
                     func main(): int = 0";
    typeck_str(ok_mutual).expect("pure mutual bare-param applications stay permitted");
}

#[test]
fn c_t06_back_edge_applications_rerun_storage_seals() {
    // C-T06 review round 2: `box<E<ptr<int>>>` reaches `E<ptr<int>>` while
    // `E` is mid-conversion; the placeholder `EnumInfo` has `payloads: []`
    // (and `StructInfo.field_skeleton` is empty), which used to skip the
    // use-site storage seal. Both enum and struct back-edges must re-run the
    // substituted payload/field seal once phase 3 completes.
    use fleen_compiler::typeck::error::TypeckErrorKind;

    let cases: Vec<(&str, &str)> = vec![
        (
            "enum E<T> { V(T), R(box<E<ptr<int>>>), N }\nfunc main(): int = 0",
            "PtrNotStorable",
        ),
        (
            "struct S<T> { v: T, next: box<S<ptr<int>>> }\nfunc main(): int = 0",
            "PtrNotStorable",
        ),
        (
            "enum E<T> { V(T), R(box<E<channel<int>>>), N }\nfunc main(): int = 0",
            "ChannelNotStorable",
        ),
        (
            "struct S<T> { v: T, next: box<S<Future<int>>> }\nfunc main(): int = 0",
            "FutureNotStorable",
        ),
    ];
    for (src, expected) in cases {
        let errs = typeck_str(src).expect_err(expected);
        let hit = errs.iter().any(|e| {
            matches!(
                (&e.kind, expected),
                (TypeckErrorKind::PtrNotStorable, "PtrNotStorable")
                    | (TypeckErrorKind::ChannelNotStorable, "ChannelNotStorable")
                    | (TypeckErrorKind::FutureNotStorable, "FutureNotStorable")
            )
        });
        assert!(hit, "expected {expected}, got {errs:?}");
    }

    // Positive control: a recursive instantiation with storable arguments
    // must not trigger any deferred storable error.
    typeck_str("enum L<T> { Cons(T, box<L<T>>), Nil }\nfunc main(): int = 0")
        .expect("storable box-indirected generic payload must stay accepted");
}

#[test]
fn c_t06_container_wrapped_param_apps_and_growth_rule() {
    // Bare-param application `E<T>` remains param indirection under a
    // container (same rule as `Forest<T>`'s `children: [Forest<T>]` fixture),
    // while bare `[E]` and concrete-arg `[E<int>]` stay unindirected cycles.
    typeck_str("enum E<T> { V(T), R([E<T>]), N }\nfunc main(): int = 0")
        .expect("array of bare-param application follows E<T> rule");
    typeck_str("struct F<T> { children: [F<T>], tag: T }\nfunc main(): int = 0")
        .expect("array of bare-param struct app follows F<T> rule");

    for bad in [
        "enum E { A, B([E]) }\nfunc main(): int = 0",
        "enum E<T> { V(T), R([E<int>]), N }\nfunc main(): int = 0",
        "enum Foo<T> { F(Foo<List<T>>), N }\nenum List<T> { Cons(T, List<T>), Nil }\nfunc main(): int = 0",
    ] {
        let errs = typeck_str(bad).expect_err(bad);
        assert!(
            errs.iter().any(|e| matches!(
                e.kind,
                fleen_compiler::typeck::error::TypeckErrorKind::RecursiveType { .. }
            )),
            "expected RecursiveType for {bad}, got {errs:?}"
        );
    }
}

#[test]
fn ptr_enum_payload_is_not_storable() {
    // 0.0.6 T04 (D1): payload storage follows the struct-field rules — a
    // `ptr<T>` payload is rejected (`PtrNotStorable` family).
    let errs = typeck_str("enum E { A, B(ptr<int>) }\nfunc main(): int = 0")
        .expect_err("a ptr payload must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::PtrNotStorable
        )),
        "expected PtrNotStorable, got {errs:?}"
    );
}

#[test]
fn eq_on_enum_values_is_rejected() {
    // 0.0.6 T04 (D3): enums have no `==` — matching via `choose` is the
    // comparison story.
    let errs = typeck_str(
        "enum Color { Red, Green }\nfunc main(): bool {\n    a = Color.Red;\n    b = Color.Green;\n    a == b\n}",
    )
    .expect_err("`==` on enum values must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::InvalidOperand { .. }
        )),
        "expected InvalidOperand for `==` on enums, got {errs:?}"
    );
}

#[test]
fn cast_enum_to_string_is_rejected() {
    // 0.0.6 T04: `as string` stays scalar-only; printing an enum requires a
    // `choose` projection.
    let errs = typeck_str(
        "enum Color { Red, Green }\nfunc main() {\n    c = Color.Red;\n    print(c as string);\n}",
    )
    .expect_err("`as string` on an enum must be rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::UnsupportedCast { .. }
        )),
        "expected UnsupportedCast, got {errs:?}"
    );
}

#[test]
fn owned_enum_requires_explicit_transfer() {
    // 0.0.6 T04 (D1): an enum with any owned payload is an owned type — a
    // consuming read needs `move` / `clone`.
    let errs = typeck_str(
        "enum Op { Add, Tag(string) }\nfunc consume(x: Op): int = 0\nfunc main(): int {\n    o = Tag(\"a\");\n    consume(o)\n}",
    )
    .expect_err("a bare owned enum read at a consuming position must fail");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::OwnedArgRequiresMove { .. }
        )),
        "expected OwnedArgRequiresMove, got {errs:?}"
    );
}

// ========== 0.0.9 T01: complementary arms compose (BUG-2 exhaustiveness) ==========

#[test]
fn complementary_zero_payload_arms_are_exhaustive() {
    // The BUG-2 repro's four arms jointly cover `Pair<Option<int>,
    // Option<int>>` although no single arm is individually total (0.0.9
    // T01): per payload position, the sub-patterns across the variant's
    // arms jointly cover `Option<int>` (Some via a binding payload, None
    // via the variant reference).
    let hir = typeck_str(
        r#"
enum Option<T> { Some(T), None }
enum Pair<A, B> { P(A, B) }

func main(): int {
    p: Pair<Option<int>, Option<int>> = Pair.P(Option.None, Option.None);
    choose p {
        when P(None, None) { print("empty"); }
        when P(Some(z), Some(w)) { print("both"); }
        when P(Some(z2), None) { print(z2 as string); }
        when P(None, Some(w2)) { print(w2 as string); }
    }
    0
}
"#,
    )
    .expect("complementary arms of one variant must jointly cover it");
    assert_eq!(hir.items.len(), 1);
}

#[test]
fn joint_coverage_with_a_gap_is_rejected() {
    // Composition is position-wise: both arms are `None` in position 1, so
    // `Some` is uncovered there and the choose is still not exhaustive.
    let errs = typeck_str(
        r#"
enum Option<T> { Some(T), None }
enum Pair<A, B> { P(A, B) }

func main(): int {
    p: Pair<Option<int>, Option<int>> = Pair.P(Option.None, Option.None);
    choose p {
        when P(Some(z), None) { print(z as string); }
        when P(None, None) { print("empty"); }
    }
    0
}
"#,
    )
    .expect_err("a payload position covered by `None` only must stay rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

// ========== 0.0.9 T01: sound joint coverage (constructor splitting) ==========

#[test]
fn cross_position_pattern_gap_is_rejected() {
    // The soundness hole this matrix composition closed (found reviewing
    // T01, rejected at `114c76c`, silently accepted by the first draft's
    // position-wise rule): both arms pool total per payload position, yet
    // `Pair.P(Some(1), Some(2))` matches neither and would fall through to
    // lower's defensive tail at runtime. The splitting engine must keep it
    // rejected — per-position totality is never the verdict.
    let errs = typeck_str(
        r#"
enum Option<T> { Some(T), None }
enum Pair<A, B> { P(A, B) }

func main(): int {
    p: Pair<Option<int>, Option<int>> = Pair.P(Option.Some(1), Option.Some(2));
    choose p {
        when P(Some(z), None) { print("left"); }
        when P(None, Some(w)) { print("right"); }
    }
    0
}
"#,
    )
    .expect_err("a cross-position hole must stay rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn result_payload_position_gap_is_rejected() {
    // A `Result` payload position splits by its constructors like any
    // other: `Ok` values are matched only by the first arm, so the
    // uncovered `Ok(…, non-5)` tuples must not hide behind a pooled
    // "each side has a binding" verdict.
    let errs = typeck_str(
        r#"
enum Pair<A, B> { P(A, B) }

func main(): int {
    p: Pair<Result<int, string>, int> = Pair.P(Ok(1), 2);
    choose move p {
        when P(Ok(a), x) { print(a as string); }
        when P(Err(e), 5) { print(e); }
    }
    0
}
"#,
    )
    .expect_err("an Ok-side payload gap must stay rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn binding_head_does_not_cover_other_arms_tuples() {
    // Position-wise totality would accept these two arms: position 0 pools
    // a binding plus `2`, position 1 pools `1` plus a binding. But each arm
    // matches a strict subset of the tuple space — `(3, 3)` matches
    // neither — so the binding head must not lend its coverage to the
    // literal-headed arm.
    let errs = typeck_str(
        r#"
enum Pair<A, B> { P(A, B) }

func main(): int {
    p: Pair<int, int> = Pair.P(3, 3);
    choose p {
        when P(x, 1) { print(x as string); }
        when P(2, y) { print(y as string); }
    }
    0
}
"#,
    )
    .expect_err("a literal arm's tuples must not be covered by a binding arm");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn tuple_scrutinee_single_total_arm_is_exhaustive() {
    // D10: a tuple has no variants, so an exhaustive `choose` over a tuple
    // reduces to element totality. `when ((A | B | C), n)` covers position 0
    // (all of `E`) and binds position 1, so the single guard-free arm is
    // accepted without `otherwise` — the pin for the DESIGN §7 claim.
    typeck_str(
        r#"
enum E { A, B, C }

func main(): int {
    t: (E, int) = (E.B, 7);
    choose t {
        when ((A | B | C), n) { n }
    }
}
"#,
    )
    .expect("a single tuple arm that is total at every position is exhaustive");
}

#[test]
fn tuple_scrutinee_partial_single_arm_needs_otherwise() {
    // `(A | B)` leaves `E.C` uncovered, so the single arm is not total and the
    // choose needs an `otherwise` fallback. This is the exact shape the
    // A-T13 record once called a full-pipeline match check — it does not
    // typecheck without `otherwise`; the corrected wording is in TICKETS.
    let errs = typeck_str(
        r#"
enum E { A, B, C }

func main(): int {
    t: (E, int) = (E.B, 7);
    choose t {
        when ((A | B), n) { n }
    }
}
"#,
    )
    .expect_err("`(A | B)` does not cover `E.C`, so the arm is not total");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn or_pattern_alternatives_compose_in_joint_coverage() {
    // D6 composition inside the coverage matrix: the or contributes both
    // alternatives (`None` covers the zero variant, `Some(0)` the payload
    // variant at one value), and together with the fully-binding second
    // arm the choose is exhaustive — although no single arm is individually
    // total, so only the joint path can accept it.
    let hir = typeck_str(
        r#"
enum Option<T> { Some(T), None }
enum Pair<A, B> { P(A, B) }

func main(): int {
    p: Pair<Option<int>, Option<int>> = Pair.P(Option.None, Option.None);
    choose p {
        when P(None | Some(0), x) { print("hit"); }
        when P(Some(y), y2) { print("rest"); }
    }
    0
}
"#,
    )
    .expect("or-pattern alternatives compose in the coverage matrix");
    assert_eq!(hir.items.len(), 1);
}

// ===== 0.1.0 A-T15: tuple patterns compose with the joint-coverage engine =====

#[test]
fn tuple_payload_position_composes_in_joint_coverage() {
    // A-T15: a tuple is a product, not a new opaque atom. A variant payload
    // whose type is a tuple splits exactly like the same product spelled as
    // two payload positions: the four complementary arms cover
    // `V((Option<int>, Option<int>))` although no arm is individually total.
    // Before this card the tuple position was opaque — the matrix stopped at
    // it, so the tuple feature made an existing 0.0.9 check stricter.
    let hir = typeck_str(
        r#"
enum Option<T> { Some(T), None }
enum Wrap { V((Option<int>, Option<int>)) }

func main(): int {
    none: Option<int> = Option.None;
    w: Wrap = Wrap.V((Option.Some(1), none));
    choose move w {
        when V((Some(x), Some(y))) { print((x + y) as string); }
        when V((Some(x2), None)) { print(x2 as string); }
        when V((None, Some(y2))) { print(y2 as string); }
        when V((None, None)) { print("none"); }
    }
    0
}
"#,
    )
    .expect("complementary arms must jointly cover a tuple payload position");
    assert_eq!(hir.items.len(), 1);
}

#[test]
fn tuple_payload_position_cross_gap_is_rejected() {
    // The soundness pin for the fix above: splitting a tuple position must
    // stay correlated, not degrade to per-position totality. `(Some, None)`
    // and `(None, Some)` pool a binding per position, yet
    // `V((Some(1), Some(2)))` matches neither — so the choose stays rejected.
    let errs = typeck_str(
        r#"
enum Option<T> { Some(T), None }
enum Wrap { V((Option<int>, Option<int>)) }

func main(): int {
    none: Option<int> = Option.None;
    w: Wrap = Wrap.V((Option.Some(1), none));
    choose move w {
        when V((Some(x), None)) { print(x as string); }
        when V((None, Some(y))) { print(y as string); }
    }
    0
}
"#,
    )
    .expect_err("a cross-position hole inside a tuple payload must stay rejected");
    assert!(
        errs.iter().any(|e| matches!(
            e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn tuple_pattern_nested_in_enum_payload_is_total() {
    // A-T15 bullet 3: `when V((a, b))` binds every position, so the single
    // guard-free arm covers the variant outright (the per-arm rule, before
    // the matrix is consulted) — the 0.0.7 nested-pattern rule extended to
    // tuples, no `otherwise` needed.
    let hir = typeck_str(
        r#"
enum Wrap { V((int, string)), Z }

func main(): int {
    w: Wrap = Wrap.V((1, "one"));
    choose move w {
        when V((n, s)) { print(s); print(n as string); }
        when Z { print("z"); }
    }
    0
}
"#,
    )
    .expect("a fully binding tuple pattern inside a payload is total");
    assert_eq!(hir.items.len(), 1);
}

#[test]
fn result_choose_otherwise_is_exhaustive() {
    // 0.0.9 T02 (PLAN D2): an `otherwise` arm makes a Result scrutinee
    // exhaustive exactly as on scalar scrutinees — the same `has_otherwise`
    // early return covers every scrutinee type. The guard in the Ok arm does
    // not count toward coverage (the §10.5 rule is unchanged); `otherwise`
    // carries the exhaustiveness, so guard + `otherwise` typechecks.
    let hir = typeck_str(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    v = choose move r {
        when Ok(x) if x > 3 { x }
        otherwise { 0 }
    };
    v
}
"#,
    )
    .expect("guard + otherwise is exhaustive on a Result scrutinee");
    assert_eq!(hir.items.len(), 1);
}

#[test]
fn result_choose_guarded_arm_without_otherwise_is_not_exhaustive() {
    // 0.0.9 T02: a guarded arm still does not count toward coverage — with
    // no `otherwise` and no unguarded duplicate, the choose is rejected.
    let errs = typeck_str(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    v = choose move r {
        when Ok(x) if x > 3 { x }
    };
    v
}
"#,
    )
    .expect_err("a guarded Ok arm alone leaves both sides uncovered");
    assert!(
        errs.iter().any(|e| matches!(
            &e.kind,
            fleen_compiler::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn result_choose_err_arm_with_otherwise_is_exhaustive() {
    // 0.0.9 T02: `otherwise` composes with a one-sided arm set — the Err
    // arm + `otherwise` (no Ok arm) is exhaustive, so lower sees an empty
    // ok chain.
    let hir = typeck_str(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    v = choose move r {
        when Err(e) { 0 - 1 }
        otherwise { 5 }
    };
    v
}
"#,
    )
    .expect("Err arm + otherwise is exhaustive on a Result scrutinee");
    assert_eq!(hir.items.len(), 1);
}
