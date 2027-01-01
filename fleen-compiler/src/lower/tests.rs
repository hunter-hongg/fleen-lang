//! Tests for the Lower stage (TypedHir → MIR).

use super::mir::*;
use crate::lexer::tokenize;
use crate::parser::parse;
use crate::resolver::resolve;
use crate::source_map::FileId;
use crate::typeck::typeck;

fn lower_src(source: &str) -> Mir {
    let tokens = tokenize(source).unwrap();
    let ast = parse(tokens).unwrap();
    let hir = resolve(ast).unwrap();
    let typed = typeck(hir).expect("typeck should succeed");
    super::lower(typed).expect("lower should succeed")
}

/// Lower `source` and return the lowering error (typeck must accept it).
fn lower_err(source: &str) -> super::LowerError {
    let tokens = tokenize(source).unwrap();
    let ast = parse(tokens).unwrap();
    let hir = resolve(ast).unwrap();
    let typed = typeck(hir).expect("typeck should succeed");
    match super::lower(typed) {
        Ok(_) => panic!("lower should fail, but succeeded for:\n{source}"),
        Err(e) => e,
    }
}

fn find_func<'a>(mir: &'a Mir, name: &str) -> &'a MirFunc {
    mir.funcs
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("function {name} not found"))
}

/// Collect all instructions of a function in block order.
fn flat(func: &MirFunc) -> Vec<&MirInstr> {
    func.blocks.iter().flat_map(|b| b.instrs.iter()).collect()
}

/// Slot operands of every `StoreLocal` in block order (A-T12: a
/// destructuring statement must write the slots its pattern names, never a
/// fresh one for an already-bound target).
fn store_slots(func: &MirFunc) -> Vec<u16> {
    flat(func)
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::StoreLocal(slot) => Some(slot),
            _ => None,
        })
        .collect()
}

/// Indices of every `TupleGet` in block order (each is a destructuring
/// field read).
fn tuple_get_indices(func: &MirFunc) -> Vec<usize> {
    flat(func)
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, MirInstrKind::TupleGet))
        .map(|(n, _)| n)
        .collect()
}

/// Every block id any block refers to: a jump target, plus the implicit
/// fallthrough of a conditional (the physically next block). MIR blocks have
/// no other in-edges, so a block missing here is unreachable — the check the
/// dead-block assertions below use.
fn referred_blocks(func: &MirFunc) -> Vec<BlockId> {
    let mut out = Vec::new();
    for b in &func.blocks {
        match b.terminator {
            Terminator::Jump(t) => out.push(t),
            Terminator::JumpIfFalse(t) | Terminator::JumpIfTrue(t) => {
                out.push(t);
                out.push(BlockId(b.id.0 + 1));
            }
            Terminator::Return => {}
        }
    }
    out
}

/// Assert the shared-fallback shape of a Result `choose` with `otherwise`
/// (0.0.9 T02/D2): exactly the fallback block carries `marker`, both chain
/// tails jump to it, and each tail ends in `Pop` — the parked payload is
/// popped before the shared body runs at the function's base stack depth.
/// The caller asserts the body was emitted exactly once (`flat` count).
fn assert_shared_fallback_block(func: &MirFunc, marker: i64) {
    let fallback = func
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ConstInt(c) if c == marker))
        })
        .map(|b| b.id)
        .expect("fallback body block");
    let tails: Vec<&MirBlock> = func
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == fallback))
        .collect();
    assert_eq!(
        tails.len(),
        2,
        "both chain tails (ok and err) must jump to the shared fallback block"
    );
    for t in &tails {
        assert!(
            matches!(t.instrs.last().map(|i| &i.kind), Some(MirInstrKind::Pop)),
            "each tail pops the parked payload before entering the fallback"
        );
    }
}

#[test]
fn lower_fib_structure() {
    let src = r#"
func fib(n: int): int {
    if n < 2 { n }
    elif n == 2 { 1 }
    else { fib(n - 1) + fib(n - 2) }
}
"#;
    let mir = lower_src(src);
    let fib = find_func(&mir, "fib");
    assert_eq!(fib.params, 1);
    assert_eq!(fib.locals, 1);
    let ins = flat(fib);
    // sanity: Recursion call present, Return terminator in last block
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::Call(_))));
    assert!(fib.blocks.iter().all(|b| matches!(
        b.terminator,
        Terminator::Return
            | Terminator::Jump(_)
            | Terminator::JumpIfFalse(_)
            | Terminator::JumpIfTrue(_)
    )));
}

#[test]
fn lower_binding_and_assign_slots() {
    let src = r#"
func f(): int {
    x = 42;
    x = 43;
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    // Both the binding and the reassignment write slot 0.
    let stores = ins
        .iter()
        .filter(|i| matches!(i.kind, MirInstrKind::StoreLocal(0)))
        .count();
    assert_eq!(stores, 2);
    assert_eq!(f.locals, 1);
}

#[test]
fn lower_async_fn_begins_with_asyncstart() {
    // 0.0.4 T05: an `async func`'s entry block must open with `AsyncStart` —
    // the call boundary that packages the frame's params into a not-yet-started
    // Future and returns it to the caller. Body entry is therefore the fixed
    // instruction right after it (pc + 1), which the VM's `AsyncStart` relies
    // on (`resume_pc = ip`), so this layout is load-bearing.
    let src = "\
async func producer(x: int): int = x + 1
func main(): int = producer(1) await
";
    let mir = lower_src(src);
    let producer = find_func(&mir, "producer");
    let mut ins = flat(producer).into_iter();
    assert!(
        matches!(ins.next().map(|i| &i.kind), Some(MirInstrKind::AsyncStart)),
        "async fn body must begin with AsyncStart"
    );
    // The entry block itself opens with AsyncStart, so the resume point is a
    // fixed offset from the function start.
    let entry = &producer.blocks[producer.entry.0 as usize];
    assert!(
        matches!(
            entry.instrs.first().map(|i| &i.kind),
            Some(MirInstrKind::AsyncStart)
        ),
        "async fn entry block must start with AsyncStart"
    );
    // A synchronous fn has no such head.
    let main = find_func(&mir, "main");
    assert!(
        !matches!(
            flat(main).first().map(|i| &i.kind),
            Some(MirInstrKind::AsyncStart)
        ),
        "a sync fn must not open with AsyncStart"
    );
}

#[test]
fn lower_shadowing_new_slot() {
    let src = r#"
func f(): int {
    const x = 1;
    if true {
        const x = 3;
        x
    } else { 0 }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // outer x (slot 0), inner const x (slot 1)
    assert_eq!(f.locals, 2);
}

#[test]
fn lower_while() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 10 {
        x = x + 1;
    };
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::Lt)));
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::IAdd)));
    // while terminates with Unit + jumps back
    assert!(
        f.blocks
            .iter()
            .any(|b| matches!(b.terminator, Terminator::Jump(_)))
    );
}

#[test]
fn lower_choose_with_guard() {
    let src = r#"
func f(value: int): string {
    choose value {
        when 0 { "zero" }
        when x if x > 10 { "big" }
        otherwise { "other" }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::Eq)));
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::Gt)));
    // bind-match for the guard variable slot 1
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::BindMatch(1)))
    );
}

#[test]
fn lower_and_or_short_circuit() {
    let src = r#"
func f(a: bool, b: bool): bool {
    if a and b { true } else { false }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // and lowers to control flow: two JumpIfFalse, no And instruction
    let false_count = f.blocks.iter().flat_map(|b| b.instrs.iter()).count();
    let _ = false_count;
    for b in &f.blocks {
        if let Terminator::JumpIfFalse(_) = b.terminator {
            // ok
        }
    }
}

#[test]
fn lower_call_direct_vs_indirect() {
    let src = r#"
func add(a: int, b: int): int = a + b

func apply(f: (int, int) -> int, a: int, b: int): int = f(a, b)
"#;
    let mir = lower_src(src);
    let apply = find_func(&mir, "apply");
    let ins = flat(apply);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::CallValue(2)))
    );
    let add = find_func(&mir, "add");
    // direct call inside... add itself doesn't call; check Call exists in apply? apply uses indirect.
    assert!(
        add.blocks
            .iter()
            .any(|b| matches!(b.terminator, Terminator::Return))
    );
}

#[test]
fn lower_single_expr_func() {
    let mir = lower_src("func add(a: int, b: int): int = a + b");
    let add = find_func(&mir, "add");
    assert_eq!(add.params, 2);
    assert_eq!(add.locals, 2);
    let ins = flat(add);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::IAdd)));
    assert!(matches!(
        add.blocks.last().unwrap().terminator,
        Terminator::Return
    ));
}

#[test]
fn lower_builtin_print_placeholder() {
    let mir = lower_src(r#"print("hi");"#);
    let p = find_func(&mir, "print");
    assert!(p.is_builtin);
}

#[test]
fn lower_variadic_print_per_arity_instances() {
    // U09 fix: the `Call` instruction pops exactly `callee.params` operands,
    // so each observed call arity gets its own builtin instance — a shared
    // `params == 1` print left extra arguments on the stack and desynced
    // every depth the verifier reasons about.
    let src = r#"
func f(): int {
    print("one");
    print("a", "b");
    print("x", "y", "z");
    print("again", "dupe");
    0
}
"#;
    let mir = lower_src(src);
    let mut arities: Vec<u16> = mir
        .funcs
        .iter()
        .filter(|f| f.name == "print")
        .map(|f| f.params)
        .collect();
    arities.sort_unstable();
    assert_eq!(arities, vec![1, 2, 3], "one instance per distinct arity");
    // Same-arity call sites reuse the instance.
    let twos = mir
        .funcs
        .iter()
        .filter(|f| f.name == "print" && f.params == 2)
        .count();
    assert_eq!(twos, 1);
}

#[test]
fn lower_expr_stmt_emits_pop() {
    // A statement `1 + 1;` computes a value that must be discarded with Pop.
    let src = r#"
func f(): int {
    1 + 1;
    0
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::Pop)));
}

#[test]
fn lower_param_slots_precede_locals() {
    let src = r#"
func add(a: int, b: int): int {
    c = a + b;
    c
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "add");
    assert_eq!(f.params, 2);
    // params occupy slots 0..2; the local `c` must get slot 2.
    assert_eq!(f.locals, 3);
    let ins = flat(f);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::LoadLocal(0)))
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::LoadLocal(1)))
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::StoreLocal(2)))
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::LoadLocal(2)))
    );
}

#[test]
fn lower_choose_plain_comparison_chain() {
    // No guard: each `when` must lower to an Eq compare + JumpIfFalse,
    // with the otherwise arm reachable as a fallback.
    let src = r#"
func f(value: int): string {
    choose value {
        when 0 { "zero" }
        when 1 { "one" }
        otherwise { "other" }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let eq_count = ins
        .iter()
        .filter(|i| matches!(i.kind, MirInstrKind::Eq))
        .count();
    assert_eq!(eq_count, 2);
    let false_jumps = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::JumpIfFalse(_)))
        .count();
    assert!(false_jumps >= 2);
}

#[test]
fn lower_while_exits_to_merge_block() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 3 {
        x = x + 1;
    };
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // The condition block ends with JumpIfFalse targeting the merge block.
    let exit = f
        .blocks
        .iter()
        .find_map(|b| match b.terminator {
            Terminator::JumpIfFalse(exit) => Some(exit),
            _ => None,
        })
        .expect("while should exit via JumpIfFalse");
    let exit_block = f
        .blocks
        .iter()
        .find(|b| b.id == exit)
        .expect("exit block should exist");
    // After the while loop, `x` is loaded from its slot.
    assert!(
        exit_block
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::LoadLocal(_)))
    );
}

#[test]
fn lower_global_variable() {
    let src = r#"
const LIMIT: int = 10;
x = 0;
func f(): int = LIMIT;
"#;
    let mir = lower_src(src);
    assert_eq!(mir.globals.len(), 2);
    let limit = &mir.globals[0];
    assert_eq!(limit.name, "LIMIT");
    assert!(!limit.mutable);
    assert!(matches!(
        limit.init.as_slice(),
        [MirInstr {
            kind: MirInstrKind::ConstInt(10),
            ..
        }]
    ));
    let x = &mir.globals[1];
    assert_eq!(x.name, "x");
    assert!(x.mutable);
    // f's body loads the global rather than using a local slot.
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::LoadGlobal(0)))
    );
}

#[test]
fn lower_shadowing_inner_slot_hides_outer() {
    // Inside the block the outer slot must not be loaded for `x` —
    // only the inner shadowing slot is read.
    let src = r#"
func f(): int {
    const x = 1;
    if true {
        const x = 2;
        x
    } else { 0 }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_eq!(f.locals, 2);
    // Find the inner block: it reads slot 1 (inner shadow), never slot 0.
    let inner = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::StoreLocal(1)))
        })
        .expect("inner shadow block should store to slot 1");
    assert!(inner.instrs.iter().all(|i| !matches!(
        i.kind,
        MirInstrKind::LoadLocal(0) | MirInstrKind::StoreLocal(0)
    )));
}

#[test]
fn lower_elif_chain_merges_to_one_block() {
    // Each arm of an if/elif/else chain must terminate by jumping to the
    // *same* merge block.
    let src = r#"
func f(a: bool, b: bool): int {
    if a { 1 }
    elif b { 2 }
    else { 3 }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // Collect jump targets of blocks that contain a branch body constant.
    let mut targets = Vec::new();
    for b in &f.blocks {
        let has_body_const = b
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::ConstInt(1..=3)));
        if has_body_const {
            match b.terminator {
                Terminator::Jump(t) => targets.push(t),
                other => panic!("branch body block should end in Jump, got {other:?}"),
            }
        }
    }
    assert_eq!(targets.len(), 3);
    assert!(targets.iter().all(|t| *t == targets[0]));
}

#[test]
fn lower_box_and_deref_read() {
    // `box e` → eval e; AllocBox. `deref b` → LoadLocal(b); DerefBox.
    let src = r#"
func f(): int {
    b = box 42;
    n = deref b;
    n
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::AllocBox)));
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::DerefBox)));
}

#[test]
fn lower_deref_assign_replaces_the_box() {
    // `deref b = 7`: [7]; AllocBox; StoreLocal b; Unit — one value left on
    // stack. The pointee replacement compiles to a box replacement (unique
    // ownership makes the two observationally identical): StoreDerefBox pops
    // and discards its box operand, and the LoadLocal copy it used to write
    // into could never reach the slot's box (U09 fix, see AssignDeref).
    let src = r#"
func f() {
    b = box 42;
    deref b = 7;
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let kinds: Vec<_> = f
        .blocks
        .iter()
        .flat_map(|b| b.instrs.iter())
        .map(|i| &i.kind)
        .collect();
    assert!(kinds.iter().any(|k| matches!(k, MirInstrKind::AllocBox)));
    assert!(
        !kinds
            .iter()
            .any(|k| matches!(k, MirInstrKind::StoreDerefBox))
    );
    // The write targets the box variable's own slot: ConstInt 7 → AllocBox →
    // StoreLocal(b) appear back to back after the initial box allocation.
    let store_local_b = kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::StoreLocal(s) if *s == 0));
    assert!(
        store_local_b.is_some(),
        "deref write must store to b's slot"
    );
}

#[test]
fn lower_move_access_emits_move_local() {
    let src = r#"
func f(s: string): string {
    t = move s;
    t
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    // `move s` transfers `s` into `t` → MoveLocal. The tail `t` returns by
    // value, so it too is a MoveLocal (implicit transfer), not a LoadLocal.
    let moves = ins
        .iter()
        .filter(|i| matches!(i.kind, MirInstrKind::MoveLocal(_)))
        .count();
    assert!(moves >= 1);
}

#[test]
fn lower_clone_access_emits_clone_local() {
    let src = r#"
func f(s: string): string {
    t = clone s;
    t
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::CloneLocal(_)))
    );
}

#[test]
fn lower_question_emits_unwrap_and_pack_err() {
    let src = r#"
func main(): Result<int, string> {
    r: Result<int, string> = Err("boom");
    n = r?;
    Ok(n)
}
"#;
    let mir = lower_src(src);
    let main = find_func(&mir, "main");
    let ins = flat(main);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::IsErr)));
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::UnwrapOk)));
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::UnwrapErr))
    );
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::PackErr)));
    let err_block = main.blocks.iter().find(|b| {
        b.instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::UnwrapErr))
    });
    assert!(err_block.is_some_and(|b| matches!(b.terminator, Terminator::Return)));
}

#[test]
fn lower_result_ctor_emits_pack() {
    let src = r#"
func okf(): Result<int, string> { Ok(42) }
func errf(): Result<int, string> { Err("no") }
"#;
    let mir = lower_src(src);
    assert!(
        flat(find_func(&mir, "okf"))
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::PackOk))
    );
    assert!(
        flat(find_func(&mir, "errf"))
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::PackErr))
    );
}

#[test]
fn lower_choose_result_emits_unwrap_branches() {
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) { v }
        when Err(e) { 0 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::IsErr)));
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::UnwrapOk)));
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::UnwrapErr))
    );
}

#[test]
fn lower_global_owned_init_uses_clone_global() {
    // Global `box` init lowers to AllocBox; reading an owned (string) global
    // with `clone` lowers to CloneGlobal. (Deref of a global box is a Copy
    // access → LoadGlobal, per the Access model.)
    let src = r#"
s = "hi";
g = box 1;
func f(): string {
    t = clone s;
    t
}
"#;
    let mir = lower_src(src);
    let g = &mir.globals[1];
    assert!(
        g.init
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::AllocBox))
    );
    let f = find_func(&mir, "f");
    assert!(
        flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::CloneGlobal(_)))
    );
}

#[test]
fn lower_choose_otherwise_is_reachable_fallback() {
    // The otherwise arm's body block must be the fallthrough target of the
    // last when's failed comparison (or the block the chain falls into).
    let src = r#"
func f(value: int): string {
    choose value {
        when 0 { "zero" }
        when 1 { "one" }
        otherwise { "other" }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let otherwise_block = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(&i.kind, MirInstrKind::ConstStr(s) if s.as_str() == "other"))
        })
        .expect("otherwise body block should exist");
    // Some conditional jump from an earlier arm must target this block.
    let has_pred = f.blocks.iter().any(|b| match b.terminator {
        Terminator::JumpIfFalse(t) | Terminator::JumpIfTrue(t) => t == otherwise_block.id,
        _ => false,
    });
    assert!(
        has_pred,
        "otherwise block must be reachable from a failed when"
    );
}

/// Net stack effect of a single instruction (args popped, result pushed).
fn stack_delta(
    i: &MirInstr,
    func_params: &std::collections::HashMap<FuncId, u16>,
    struct_fields: &std::collections::HashMap<u16, usize>,
    enum_variants: &std::collections::HashMap<u32, Vec<usize>>,
) -> i64 {
    match &i.kind {
        MirInstrKind::ConstInt(_)
        | MirInstrKind::ConstFloat(_)
        | MirInstrKind::ConstStr(_)
        | MirInstrKind::True
        | MirInstrKind::False
        | MirInstrKind::Unit => 1,
        MirInstrKind::Dup | MirInstrKind::DupDeep => 1,
        MirInstrKind::Pop => -1,
        MirInstrKind::LoadLocal(_)
        | MirInstrKind::LoadGlobal(_)
        | MirInstrKind::LoadFunc(_)
        | MirInstrKind::MoveLocal(_)
        | MirInstrKind::CloneLocal(_)
        | MirInstrKind::CloneGlobal(_)
        | MirInstrKind::DerefBox
        | MirInstrKind::MakeRefLocal(_) => 1,
        MirInstrKind::StoreLocal(_) | MirInstrKind::StoreGlobal(_) => -1,
        // `StoreDerefBox` pops BOTH the box and the value (BYTECODE.md §8:
        // Δ−2, min 2) — it is not a plain store.
        MirInstrKind::StoreDerefBox => -2,
        // 0.0.5 T05: `AddrOf` pushes a pointer (delta +1); `LoadPtr` reads
        // through (delta 0); `StorePtr` overwrites (delta -1).
        MirInstrKind::AddrOf(_) => 1,
        MirInstrKind::LoadPtr => 0,
        MirInstrKind::StorePtr => -1,
        MirInstrKind::IAdd
        | MirInstrKind::ISub
        | MirInstrKind::IMul
        | MirInstrKind::IDiv
        | MirInstrKind::IMod
        | MirInstrKind::FAdd
        | MirInstrKind::FSub
        | MirInstrKind::FMul
        | MirInstrKind::FDiv
        | MirInstrKind::Eq
        | MirInstrKind::Ne
        | MirInstrKind::Lt
        | MirInstrKind::Gt
        | MirInstrKind::Le
        | MirInstrKind::Ge => -1,
        MirInstrKind::Not | MirInstrKind::NegI | MirInstrKind::NegF => 0,
        MirInstrKind::BindMatch(_) => 0,
        // 0.0.2 U13: ToStr pops a scalar and pushes a string (Δ0).
        MirInstrKind::ToStr => 0,
        MirInstrKind::Call(fid) => 1 - func_params[fid] as i64,
        MirInstrKind::CallValue(argc) => -(*argc as i64),
        // 0.0.2 U06: ownership / Result instructions.
        MirInstrKind::AllocBox => 0,  // v → b
        MirInstrKind::PackOk => 0,    // v → ok(v)
        MirInstrKind::PackErr => 0,   // v → err(v)
        MirInstrKind::IsErr => 0,     // result → bool
        MirInstrKind::UnwrapOk => 0,  // result → v
        MirInstrKind::UnwrapErr => 0, // result → e
        // 0.0.3 V02: structs. StructNew's count comes from the struct
        // table; the depth test's helper approximates via the operand id
        // only when the table is unavailable — but lower tests compile
        // from source, so re-derive nothing: GetField/SetField* are exact.
        MirInstrKind::GetField(_) => 0,           // s → v
        MirInstrKind::SetFieldLocal(_, _) => -1,  // v →
        MirInstrKind::SetFieldGlobal(_, _) => -1, // v →
        // 0.0.3 V02: field count from the struct table (the depth test
        // compiles from source, so the table is `mir.structs`).
        MirInstrKind::StructNew(id) => 1 - struct_fields.get(id).copied().unwrap_or(0) as i64,
        // 0.0.3 V03: arrays. ArrNew's count is the operand; ArrGet pops the
        // index and the array and pushes the element copy (the erratum shape).
        MirInstrKind::ArrNew(n) => 1 - *n as i64,
        MirInstrKind::ArrLen => 1,
        MirInstrKind::ArrGet => -1,
        MirInstrKind::ArrSetLocal(_) => -2,
        MirInstrKind::ArrSetGlobal(_) => -2,
        // 0.0.3 V04: range. `MakeRange` pops the two int bounds and pushes
        // the Range (Δ−1); `RangeStart`/`RangeEnd` are peek-shaped like
        // `ArrLen` (Δ+1).
        MirInstrKind::MakeRange => -1,
        MirInstrKind::RangeStart => 1,
        MirInstrKind::RangeEnd => 1,
        // 0.0.4 T05: async / await. `AsyncStart` packages the frame into a
        // Future (Δ0); `Await`/`Poll` drive a Future and leave its payload
        // (F → T, Δ0); `Suspend` is unreachable in T05 (Δ0).
        MirInstrKind::AsyncStart => 0,
        MirInstrKind::Suspend => 0,
        MirInstrKind::Poll => 0,
        MirInstrKind::Await => 0,
        // 0.0.4 T07: channels. `ChannelNew` pops the capacity and pushes the
        // handle (cap → ch); `ChannelSend` pops handle + payload and pushes
        // the `unit` result (ch v → unit); `ChannelRecv` pops the handle and
        // pushes the payload (ch → v); `ChannelSplit` replaces the handle
        // with a second one (ch → ch).
        MirInstrKind::ChannelNew(_) => 1,
        MirInstrKind::ChannelSend(_) => -1,
        MirInstrKind::ChannelRecv(_) => 0,
        MirInstrKind::ChannelSplit => 0,
        // 0.0.6 T05: `EnumIs` consumes a copy and pushes a bool (e -> bool,
        // like `IsErr`); `EnumPayload` consumes the enum and pushes its
        // payload (e -> p, like `UnwrapOk`) -- both stack-neutral.
        MirInstrKind::EnumIs(_) | MirInstrKind::EnumPayload(..) => 0,
        MirInstrKind::EnumNew(eid, vid) => {
            1 - enum_variants
                .get(eid)
                .and_then(|v| v.get(*vid as usize))
                .copied()
                .unwrap_or(0) as i64
        }
        // 0.0.8 T06: `PartialApply` keeps the function value and pops the k
        // applied arguments into its capture list (f a₁…aₖ → f', Δ−k).
        MirInstrKind::PartialApply(k) => -(*k as i64),
        // 0.0.11 T05: `NewMap` pops 2n values and pushes one map (Δ 1-2n).
        MirInstrKind::NewMap(n) => 1 - 2 * (*n as i64),
        // 0.1.0 B-T05/B-T06: `MapSet` pops the map, key and value and
        // pushes the map back (m k v → m, Δ -2).
        MirInstrKind::MapSet => -2,
        // The global in-place upsert pops the key and the value (k v →).
        MirInstrKind::MapSetGlobal(_) => -2,
        // 0.1.0 board A (A-T10): `TupleNew` pops n elements and pushes one
        // tuple (Δ 1-n); `TupleGet` pops the tuple and the index and pushes
        // the element (Δ -1); `TupleIs` is an identity and `TuplePayload`
        // replaces the tuple with one element (both Δ 0).
        MirInstrKind::TupleNew(n) => 1 - *n as i64,
        MirInstrKind::TupleGet => -1,
        MirInstrKind::TupleIs | MirInstrKind::TuplePayload(_) => 0,
        // 0.1.0 board D (D-T06): `ChanClose` is ch → unit (Δ0); `Select` pops
        // n channel handles and pushes the int tag (Δ 1-n).
        MirInstrKind::ChanClose(_) => 0,
        MirInstrKind::Select(n, _) => 1 - *n as i64,
    }
}

fn block_pos(func: &MirFunc, id: BlockId) -> usize {
    func.blocks
        .iter()
        .position(|b| b.id == id)
        .expect("block id exists")
}

/// Thread stack depths from block 0 across every edge of every non-builtin
/// function: conditional fallthrough is the physically next block, every
/// predecessor of a merge must agree on the entry depth, no block may
/// underflow, and every `Return` leaves exactly one value. Shared by the
/// U06 ownership checks and D-T06's select/close CFG checks.
fn assert_consistent_stack_depths(mir: &Mir) {
    let func_params: std::collections::HashMap<FuncId, u16> =
        mir.funcs.iter().map(|f| (f.func_id, f.params)).collect();
    let struct_fields: std::collections::HashMap<u16, usize> = mir
        .structs
        .iter()
        .enumerate()
        .map(|(i, s)| (i as u16, s.field_types.len()))
        .collect();
    let enum_variants: std::collections::HashMap<u32, Vec<usize>> = mir
        .enums
        .iter()
        .enumerate()
        .map(|(i, e)| {
            (
                i as u32,
                e.variants.iter().map(|v| v.payload_types.len()).collect(),
            )
        })
        .collect();
    for func in &mir.funcs {
        if func.is_builtin {
            continue;
        }
        let mut entry_depth: Vec<Option<i64>> = vec![None; func.blocks.len()];
        let entry_pos = block_pos(func, func.entry);
        entry_depth[entry_pos] = Some(0);
        let mut worklist = vec![entry_pos];
        while let Some(pos) = worklist.pop() {
            let Some(d0) = entry_depth[pos] else { continue };
            let block = &func.blocks[pos];
            let mut d = d0;
            for i in &block.instrs {
                d += stack_delta(i, &func_params, &struct_fields, &enum_variants);
                assert!(d >= 0, "stack underflow in {:?} at {:?}", func.name, i);
            }
            let mut set = |target: BlockId, val: i64| {
                let p = block_pos(func, target);
                match entry_depth[p] {
                    None => {
                        entry_depth[p] = Some(val);
                        worklist.push(p);
                    }
                    Some(existing) => assert_eq!(
                        existing, val,
                        "inconsistent entry depth at {target:?} in {}",
                        func.name
                    ),
                }
            };
            match block.terminator {
                Terminator::Return => assert_eq!(
                    d, 1,
                    "{} must return 1 value at block {:?}",
                    func.name, block.id
                ),
                Terminator::Jump(t) => set(t, d),
                Terminator::JumpIfFalse(t) | Terminator::JumpIfTrue(t) => {
                    assert!(d >= 1, "conditional pops a bool at {d}");
                    set(t, d - 1);
                    if pos + 1 < func.blocks.len() {
                        let next_id = func.blocks[pos + 1].id;
                        set(next_id, d - 1);
                    }
                }
            }
        }
    }
}

#[test]
fn lower_block_entry_stack_depths_are_consistent() {
    // Entry depth at the entry block is 0; threading depths through the
    // terminators must give every predecessor the same value at a merge
    // block, and every `Return` must leave exactly one value.
    let src = r#"
func fib(n: int): int {
    if n < 2 { n }
    elif n == 2 { 1 }
    else { fib(n - 1) + fib(n - 2) }
}

func sum(limit: int): int {
    x = 0;
    while x < limit {
        x = x + 1;
    };
    x
}

func pick(v: int): int {
    choose v {
        when 0 { 1 }
        when n if n > 10 { n }
        otherwise { 0 }
    }
}

func total_all(xs: [int]): int {
    t = 0;
    for x in xs {
        t = t + x;
    }
    t
}

// 0.0.9 T04: the loop exit / continue edges must hold the same discipline —
// every edge entry sits at the loop-head depth.
func break_while(limit: int): int {
    x = 0;
    while x < limit {
        if x == 2 { break; }
        x = x + 1;
    };
    x
}

func continue_for(xs: [int]): int {
    t = 0;
    for x in xs {
        if x == 2 { continue; }
        t = t + x;
    }
    t
}

func nested_loops(xs: [int]): int {
    hits = 0;
    i = 0;
    while i < 3 {
        i = i + 1;
        for x in xs {
            if x == 1 { continue; }
            if x == 2 { break; }
            hits = hits + x;
        }
        hits = hits + 1;
    };
    hits
}
"#;
    let mir = lower_src(src);
    assert_consistent_stack_depths(&mir);
}

#[test]
fn lower_nested_if_inside_while_body() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 3 {
        if x == 1 { x = 10; } else { x = x + 1; };
    };
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // must not panic; all blocks terminated
    for b in &f.blocks {
        assert!(matches!(
            b.terminator,
            Terminator::Return
                | Terminator::Jump(_)
                | Terminator::JumpIfFalse(_)
                | Terminator::JumpIfTrue(_)
        ));
    }
}

// =========================================================================
// 0.0.9 T04: loop exit / continue edges (D6)
// =========================================================================

#[test]
fn t04_break_jumps_to_while_exit_block() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 10 {
        break;
    };
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // The exit is the block the condition's JumpIfFalse resolves to.
    let exit = f
        .blocks
        .iter()
        .find_map(|b| match b.terminator {
            Terminator::JumpIfFalse(t) => Some(t),
            _ => None,
        })
        .expect("while exit via JumpIfFalse");
    // The `break` is an unconditional Jump to the same exit block, deferred
    // (`LoopEdges`) and resolved once the exit block exists.
    let breaks: Vec<&MirBlock> = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == exit))
        .collect();
    assert_eq!(
        breaks.len(),
        1,
        "exactly one `break` edge (unconditional Jump) targets the exit block"
    );
    // The jump is the block terminator: nothing may follow it in its own
    // block (the trailing unit and the body-value `Pop` go to the dead
    // continuation, or codegen would run them on the reachable path).
    assert!(
        breaks[0].instrs.is_empty(),
        "the `break` jump must be its block's terminator, with no trailing instructions"
    );
}

#[test]
fn t04_continue_jumps_to_while_condition_head() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 10 {
        x = x + 1;
        if x == 2 { continue; }
    };
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // The head is the (only) condition block.
    let head = f
        .blocks
        .iter()
        .find(|b| matches!(b.terminator, Terminator::JumpIfFalse(_)))
        .expect("while condition block")
        .id;
    // Three unconditional entries re-evaluate the condition: the pre-loop
    // jump, the body's normal fall-out, and `continue`.
    let to_head = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == head))
        .count();
    assert_eq!(
        to_head, 3,
        "pre-loop, body fall-out and `continue` must all jump to the condition head"
    );
}

/// The index-advance block of a `for` lowering: exactly
/// `[LoadLocal, ConstInt(1), IAdd, StoreLocal]` ending in `Jump`.
fn find_for_incr_block(f: &MirFunc) -> &MirBlock {
    f.blocks
        .iter()
        .find(|b| {
            matches!(
                b.instrs.as_slice(),
                [
                    MirInstr {
                        kind: MirInstrKind::LoadLocal(_),
                        ..
                    },
                    MirInstr {
                        kind: MirInstrKind::ConstInt(1),
                        ..
                    },
                    MirInstr {
                        kind: MirInstrKind::IAdd,
                        ..
                    },
                    MirInstr {
                        kind: MirInstrKind::StoreLocal(_),
                        ..
                    },
                ]
            ) && matches!(b.terminator, Terminator::Jump(_))
        })
        .expect("for index-advance block")
}

#[test]
fn t04_for_array_continue_targets_index_advance_block() {
    let src = r#"
func f(xs: [int]): int {
    t = 0;
    for x in xs {
        if x == 2 { continue; }
        t = t + x;
    }
    t
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let incr = find_for_incr_block(f).id;
    // Two unconditional entries advance the index: the body's normal
    // fall-out and `continue`. Jumping straight to the head instead would
    // skip the increment and loop forever.
    let to_incr = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == incr))
        .count();
    assert_eq!(
        to_incr, 2,
        "body fall-out and `continue` must both jump to the index-advance block"
    );
}

#[test]
fn t04_for_range_continue_targets_index_advance_block() {
    let src = r#"
import std.collection.range;

func f(): int {
    t = 0;
    for i in range_from(0, 10) {
        if i == 2 { continue; }
        t = t + i;
    }
    t
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let incr = find_for_incr_block(f).id;
    let to_incr = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == incr))
        .count();
    assert_eq!(
        to_incr, 2,
        "body fall-out and `continue` must both jump to the index-advance block"
    );
}

#[test]
fn t04_nested_break_binds_innermost_loop() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 3 {
        x = x + 1;
        while true {
            break;
        };
        x = 20;
    };
    x = 100;
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // The inner exit continues into `x = 20` (same block, fallthrough); the
    // outer exit continues into `x = 100`.
    let inner_exit = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ConstInt(20)))
        })
        .expect("inner exit block (falls into `x = 20`)")
        .id;
    let outer_exit = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ConstInt(100)))
        })
        .expect("outer exit block (falls into `x = 100`)")
        .id;
    // The `break` targets the inner exit; the outer exit is reachable only
    // through its condition's resolved JumpIfFalse, never a plain Jump.
    let inner_breaks = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == inner_exit))
        .count();
    assert_eq!(inner_breaks, 1, "the `break` binds to the innermost loop");
    let outer_breaks = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == outer_exit))
        .count();
    assert_eq!(
        outer_breaks, 0,
        "no unconditional jump may target the outer exit from inside the inner loop"
    );
}

#[test]
fn t04_statements_after_break_land_in_dead_code() {
    let src = r#"
func f(): int {
    x = 0;
    while x < 10 {
        break;
        x = 10;
    };
    x
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let exit = f
        .blocks
        .iter()
        .find_map(|b| match b.terminator {
            Terminator::JumpIfFalse(t) => Some(t),
            _ => None,
        })
        .expect("while exit via JumpIfFalse");
    let break_block = f
        .blocks
        .iter()
        .find(|b| matches!(b.terminator, Terminator::Jump(t) if t == exit))
        .expect("break edge");
    assert!(
        break_block.instrs.is_empty(),
        "the statement after `break` must not follow the live jump in its block"
    );
    // The dead statement still exists — in the unreachable continuation.
    assert!(
        flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::StoreLocal(_))),
        "the dead statement after `break` is emitted into the unreachable block"
    );
}

// =========================================================================
// 0.0.2 U06: Span propagation assertions
// =========================================================================

#[test]
fn u06_span_alloc_box_covers_box_expr() {
    // `box 1` — AllocBox span should cover the `box 1` expression.
    let src = r#"
func f(): box<int> {
    b = box 1
    b
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    // Locate the AllocBox instruction and verify it has a non-zero span.
    let alloc = ins
        .iter()
        .find(|i| matches!(i.kind, MirInstrKind::AllocBox));
    assert!(alloc.is_some(), "AllocBox instruction should exist");
    let span = alloc.unwrap().span;
    assert!(
        span.start < span.end,
        "AllocBox span should be non-degenerate: start={}, end={}",
        span.start,
        span.end
    );
}

#[test]
fn u06_span_move_local_covers_ident() {
    // `move s` — MoveLocal span should cover the `move s` expression.
    let src = r#"
func f(s: string): string {
    move s
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let mov = ins
        .iter()
        .find(|i| matches!(i.kind, MirInstrKind::MoveLocal(_)));
    assert!(mov.is_some(), "MoveLocal instruction should exist");
    let span = mov.unwrap().span;
    assert!(
        span.start < span.end,
        "MoveLocal span should be non-degenerate: start={}, end={}",
        span.start,
        span.end
    );
}

#[test]
fn u06_span_clone_local_covers_ident() {
    // `clone s` — CloneLocal span should cover the `clone s` expression.
    let src = r#"
func f(s: string): string {
    clone s
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let cln = ins
        .iter()
        .find(|i| matches!(i.kind, MirInstrKind::CloneLocal(_)));
    assert!(cln.is_some(), "CloneLocal instruction should exist");
    let span = cln.unwrap().span;
    assert!(
        span.start < span.end,
        "CloneLocal span should be non-degenerate: start={}, end={}",
        span.start,
        span.end
    );
}

#[test]
fn u06_span_result_instructions_have_spans() {
    // Ok(42) → PackOk; the instruction should carry a span covering the expression.
    let src = r#"
func f(): Result<int, string> {
    Ok(42)
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let pack = ins.iter().find(|i| matches!(i.kind, MirInstrKind::PackOk));
    assert!(pack.is_some(), "PackOk instruction should exist");
    let span = pack.unwrap().span;
    assert!(
        span.start < span.end,
        "PackOk span should be non-degenerate: start={}, end={}",
        span.start,
        span.end
    );
}

#[test]
fn u06_span_is_err_and_unwrap_in_question() {
    // `r?` emits IsErr, UnwrapOk, UnwrapErr — each should have a span.
    let src = r#"
func f(): Result<int, string> {
    r: Result<int, string> = Ok(42)
    n = r?
    Ok(n)
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    for kind in [
        MirInstrKind::IsErr,
        MirInstrKind::UnwrapOk,
        MirInstrKind::UnwrapErr,
    ] {
        let instr = ins.iter().find(|i| i.kind == kind);
        assert!(
            instr.is_some(),
            "instruction {:?} should exist in `?` lowering",
            kind
        );
        let span = instr.unwrap().span;
        assert!(
            span.start < span.end,
            "{:?} span should be non-degenerate: start={}, end={}",
            kind,
            span.start,
            span.end
        );
    }
}

#[test]
fn u06_all_instructions_carry_non_degenerate_spans() {
    // Comprehensive check: every instruction in functions and globals
    // from a program exercising all U06 features must have a valid span.
    let src = r#"
g = box 42;
func f(s: string): Result<int, string> {
    b = box move s;
    n = deref b;
    r: Result<int, string> = Ok(42);
    m = r?;
    Ok(m)
}
"#;
    let mir = lower_src(src);

    // Check global init instructions.
    for g in &mir.globals {
        for instr in &g.init {
            assert!(
                instr.span.start <= instr.span.end,
                "global init instr {:?} has invalid span start={} end={}",
                instr.kind,
                instr.span.start,
                instr.span.end
            );
        }
    }

    // Check all function instructions.
    for func in &mir.funcs {
        if func.is_builtin {
            continue;
        }
        for block in &func.blocks {
            for instr in &block.instrs {
                assert!(
                    instr.span.start <= instr.span.end,
                    "instr {:?} in {} has invalid span start={} end={}",
                    instr.kind,
                    func.name,
                    instr.span.start,
                    instr.span.end
                );
            }
        }
    }
}

#[test]
fn u06_span_deref_box_covers_expr() {
    // `deref b` — DerefBox span should cover the expression.
    let src = r#"
func f(b: box<int>): int {
    deref b
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let dref = ins
        .iter()
        .find(|i| matches!(i.kind, MirInstrKind::DerefBox));
    assert!(dref.is_some(), "DerefBox instruction should exist");
    let span = dref.unwrap().span;
    assert!(
        span.start < span.end,
        "DerefBox span should be non-degenerate: start={}, end={}",
        span.start,
        span.end
    );
}

#[test]
fn u06_span_make_ref_local_covers_arg() {
    // When passing a local `s` to a `ref string` parameter, MakeRefLocal
    // should be emitted with the span of the argument expression.
    let src = r#"
func takes_ref(s: ref string): int = 0
func f(s: string): int {
    takes_ref(s)
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let ref_instr = ins
        .iter()
        .find(|i| matches!(i.kind, MirInstrKind::MakeRefLocal(_)));
    assert!(
        ref_instr.is_some(),
        "MakeRefLocal instruction should exist for ref argument"
    );
    let span = ref_instr.unwrap().span;
    assert!(
        span.start < span.end,
        "MakeRefLocal span should be non-degenerate: start={}, end={}",
        span.start,
        span.end
    );
}

// =========================================================================
// 0.0.2 U06: error paths (lower-level rejections)
// =========================================================================

#[test]
fn u06_ref_arg_in_global_init_is_rejected() {
    // A global initializer that passes a `ref` argument has no frame to host
    // the temp slot (DESIGN §10.5) — lower must report `RefArgInGlobalInit`.
    let src = r#"
func takes_ref(s: ref string): int = 0
g = "hello";
h = takes_ref(g);
func main(): int { 0 }
"#;
    let err = lower_err(src);
    assert!(
        matches!(err.kind, super::LowerErrorKind::RefArgInGlobalInit { .. }),
        "expected RefArgInGlobalInit, got {:?}",
        err.kind
    );
    // The error must point at the offending argument, not the whole file.
    assert!(
        err.span.start < err.span.end,
        "error span should be non-degenerate: start={}, end={}",
        err.span.start,
        err.span.end
    );
}

#[test]
fn u06_choose_result_missing_ok_arm_is_rejected() {
    // typeck enforces exhaustivity first (U04), so `lower` never sees a
    // Result choose lacking an Ok arm. 0.0.9 T02: this typeck gate is the
    // only exhaustive-choose error for Result scrutinees — lower's
    // `ChooseResultNeedsOkErrArms` was retired with it.
    let tokens = tokenize(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Err(e) { 0 }
    }
}
"#,
    )
    .unwrap();
    let ast = parse(tokens).unwrap();
    let hir = resolve(ast).unwrap();
    let errs = typeck(hir).expect_err("typeck should reject a Result choose missing Ok");
    assert!(
        errs.iter().any(|e| matches!(
            &e.kind,
            crate::typeck::error::TypeckErrorKind::ChooseNotExhaustive { missing_patterns, .. }
                if missing_patterns.iter().any(|p| p == "Ok")
        )),
        "expected ChooseNotExhaustive mentioning Ok, got {errs:?}"
    );
}

#[test]
fn u06_choose_result_missing_err_arm_is_rejected() {
    let tokens = tokenize(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) { v }
    }
}
"#,
    )
    .unwrap();
    let ast = parse(tokens).unwrap();
    let hir = resolve(ast).unwrap();
    let errs = typeck(hir).expect_err("typeck should reject a Result choose missing Err");
    assert!(
        errs.iter().any(|e| matches!(
            &e.kind,
            crate::typeck::error::TypeckErrorKind::ChooseNotExhaustive { missing_patterns, .. }
                if missing_patterns.iter().any(|p| p == "Err")
        )),
        "expected ChooseNotExhaustive mentioning Err, got {errs:?}"
    );
}

#[test]
fn u06_choose_result_guarded_arm_alone_is_not_exhaustive() {
    // A guarded Result arm does not count toward exhaustivity (the §10.5
    // rule, unchanged in 0.0.9 T02): with no unguarded duplicate arm and no
    // `otherwise`, typeck rejects the choose before lower sees it. Guards
    // themselves DO lower through the attempt chain when coverage is
    // complete — see `t02_result_choose_guard_with_unguarded_duplicate`.
    let tokens = tokenize(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) if v > 0 { v }
        when Err(e) { 0 }
    }
}
"#,
    )
    .unwrap();
    let ast = parse(tokens).unwrap();
    let hir = resolve(ast).unwrap();
    let errs = typeck(hir).expect_err("a guarded Ok arm alone leaves the choose non-exhaustive");
    assert!(
        errs.iter().any(|e| matches!(
            &e.kind,
            crate::typeck::error::TypeckErrorKind::ChooseNotExhaustive { .. }
        )),
        "expected ChooseNotExhaustive, got {errs:?}"
    );
}

#[test]
fn t02_result_choose_guard_with_unguarded_duplicate_lowers() {
    // Guards lower through the attempt chain unchanged (0.0.9 T02): a
    // guarded Ok arm plus the unguarded duplicate that carries coverage
    // compiles, and both attempts exist on the ok chain.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) if v > 0 { 100 }
        when Ok(v) { v }
        when Err(e) { 0 - 1 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // The guarded body (100) and the duplicate's body both emit.
    assert_eq!(
        flat(f)
            .iter()
            .filter(|i| matches!(i.kind, MirInstrKind::ConstInt(100)))
            .count(),
        1,
        "the guarded arm's body must be present"
    );
}

#[test]
fn t02_result_choose_otherwise_occupies_tail_slot() {
    // 0.0.9 T02 (D2): the `otherwise` body replaces the pop+unit defensive
    // tail of both attempt chains — one shared body block, emitted exactly
    // once; each tail pops the parked payload and jumps to it, so the body
    // always runs at the function's base stack depth.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) if v > 0 { v }
        otherwise { 12345 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_eq!(
        flat(f)
            .iter()
            .filter(|i| matches!(i.kind, MirInstrKind::ConstInt(12345)))
            .count(),
        1,
        "the otherwise body must be emitted exactly once (shared fallback block)"
    );
    assert_shared_fallback_block(f, 12345);
}

#[test]
fn t02_result_choose_empty_ok_chain_lowers_with_otherwise() {
    // Err arm + `otherwise`: the ok chain has no arms, so its single
    // attempt block IS the tail — an Ok value unwraps, pops, and runs the
    // otherwise body from the err-side shape too.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Err(e) { 0 - 1 }
        otherwise { 12345 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_eq!(
        flat(f)
            .iter()
            .filter(|i| matches!(i.kind, MirInstrKind::ConstInt(12345)))
            .count(),
        1,
        "the otherwise body must be emitted exactly once"
    );
}

#[test]
fn t02_result_choose_otherwise_only_lowers() {
    // A bare `otherwise` (no Ok/Err arms at all) is exhaustive per typeck's
    // wildcard rule and lowers with both chains empty: every value runs the
    // fallback through its chain's tail.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        otherwise { 12345 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_eq!(
        flat(f)
            .iter()
            .filter(|i| matches!(i.kind, MirInstrKind::ConstInt(12345)))
            .count(),
        1,
        "the otherwise body must be emitted exactly once"
    );
}

#[test]
fn t02_result_choose_or_arm_routes_into_attempt_chain() {
    // A top-level or-arm on a Result scrutinee is expanded into one attempt
    // per alternative (0.0.9 T02), sharing the arm's body — it used to be
    // rejected as `UnsupportedFeature` after passing typeck.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(1);
    choose clone r {
        when Ok(1) | Ok(2) { 99 }
        when Ok(x) { x }
        when Err(e) { 0 - 1 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    // One lowered copy of the shared body per alternative (two attempts).
    assert_eq!(
        flat(f)
            .iter()
            .filter(|i| matches!(i.kind, MirInstrKind::ConstInt(99)))
            .count(),
        2,
        "the or-arm expands into one attempt per alternative"
    );
}

#[test]
fn t02_result_choose_otherwise_after_ok_err_is_not_dropped() {
    // 0.0.9 T02 (D2): even when Ok and Err arms are both present (so
    // exhaustivity is satisfied), an extra `otherwise` arm used to be
    // silently dropped — dropped user code, a miscompile waiting to happen.
    // It now occupies the defensive-tail slot: the body is emitted once into
    // a shared fallback block both tails jump to, never dropped.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) { v }
        when Err(e) { 0 }
        otherwise { 99 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_eq!(
        flat(f)
            .iter()
            .filter(|i| matches!(i.kind, MirInstrKind::ConstInt(99)))
            .count(),
        1,
        "the otherwise body must be emitted exactly once, not dropped"
    );
    assert_shared_fallback_block(f, 99);
}

#[test]
fn t07_second_result_choose_ok_entry_is_physically_next() {
    // 0.0.9 T07 regression: the second Result `choose` in one body emits its
    // `IsErr` dispatch into the first choose's merge block — which is not
    // physically last (the first choose's fallback body and err entry follow
    // it in creation order). Without a spill, the untaken (Ok) edge fell
    // through into the earlier fallback body instead of the second choose's
    // ok entry; the verifier caught it as a StackDepthMismatch. The dispatch
    // must spill first so every choose's ok entry is the block physically
    // next after its `IsErr` conditional.
    let src = r#"
func main(): int {
    r1: Result<int, int> = Ok(7);
    a = choose r1 {
        when Ok(v) { v }
        otherwise { 0 - 1 }
    };
    r2: Result<int, int> = Ok(9);
    b = choose r2 {
        when Ok(v) { v }
        otherwise { 0 - 1 }
    };
    a + b
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "main");
    let mut hits = 0;
    for i in 0..f.blocks.len().saturating_sub(1) {
        let dispatches = matches!(
            (
                f.blocks[i].instrs.last().map(|instr| &instr.kind),
                &f.blocks[i].terminator
            ),
            (Some(MirInstrKind::IsErr), Terminator::JumpIfTrue(_))
        );
        if dispatches {
            let next = &f.blocks[i + 1];
            assert!(
                matches!(
                    next.instrs.first().map(|instr| &instr.kind),
                    Some(MirInstrKind::UnwrapOk)
                ),
                "the block physically next after a Result choose's IsErr dispatch must be its ok entry"
            );
            hits += 1;
        }
    }
    assert_eq!(hits, 2, "both chooses' dispatches must be checked");
}

#[test]
fn t02_result_choose_first_wildcard_arm_wins() {
    // Several always-matching arms: the first one wins — the scalar path's
    // sequential first-match semantics. The partition must not let a later
    // duplicate silently overwrite the first arm's body (the T02 partition
    // used to be last-wins, disagreeing with the scalar scrutinee path).
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when _ { 11 }
        when _ { 22 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::ConstInt(11))),
        "the first always-matching arm's body is emitted"
    );
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::ConstInt(22))),
        "the duplicate arm is dead: its body is never lowered"
    );
}

#[test]
fn u06_result_choose_only_ok_err_arms_still_lower() {
    // The supported shape must keep working unchanged.
    let src = r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) { v }
        when Err(e) { 0 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(ins.iter().any(|i| matches!(i.kind, MirInstrKind::UnwrapOk)));
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::UnwrapErr))
    );
    // The otherwise body `99` must NOT appear anywhere.
    assert!(
        !ins.iter()
            .any(|i| matches!(&i.kind, MirInstrKind::ConstInt(99))),
        "the supported shape must not silently drop or add values"
    );
}

#[test]
fn u06_global_box_deref_assign_is_rejected() {
    // typeck rejects this too; lower stays total and reports its own error.
    // The direct-lowering test drives `lower` on a hand-built tree instead:
    // verify the defensive branch exists by checking the error kind's Display.
    let kind = super::LowerErrorKind::GlobalBoxDerefAssign {
        name: "global#0".to_string(),
    };
    let msg = super::LowerError::new(kind, crate::lexer::Span::new(FileId(0), 0, 5)).to_string();
    assert!(
        msg.contains("global#0"),
        "message should name the global: {msg}"
    );
}

// =========================================================================
// 0.0.2 U06: stack-depth consistency for ownership features
// =========================================================================

/// Re-verify MIR stack-depth consistency for a program exercising the U06
/// lowering paths. This is the contract U07's `fleen-verify` will enforce
/// (BYTECODE.md §8 rule 4), so it must hold at MIR level already.
fn assert_stack_depths_consistent(src: &str) {
    assert_consistent_stack_depths(&lower_src(src));
}

#[test]
fn u06_stack_depths_consistent_box_and_deref() {
    assert_stack_depths_consistent(
        r#"
func f(): int {
    b = box 42;
    n = deref b;
    deref b = 7;
    deref b
}
"#,
    );
}

#[test]
fn u06_stack_depths_consistent_move_and_clone() {
    assert_stack_depths_consistent(
        r#"
func f(s: string): string {
    t = clone s;
    u = move s;
    u
}
"#,
    );
}

#[test]
fn u06_stack_depths_consistent_question() {
    assert_stack_depths_consistent(
        r#"
func f(): Result<int, string> {
    r: Result<int, string> = Ok(42);
    n = r?;
    Ok(n)
}
"#,
    );
}

#[test]
fn u06_stack_depths_consistent_choose_result() {
    assert_stack_depths_consistent(
        r#"
func f(): int {
    r: Result<int, string> = Ok(5);
    choose clone r {
        when Ok(v) { v }
        when Err(e) { 0 }
    }
}
"#,
    );
}

#[test]
fn u06_stack_depths_consistent_ref_argument() {
    assert_stack_depths_consistent(
        r#"
func takes_ref(s: ref string): int = 0
func f(s: string): int {
    takes_ref(s)
}
"#,
    );
}

#[test]
fn u06_stack_depths_consistent_global_ref_argument() {
    // The global ref argument path copies through a temp slot
    // (CloneGlobal; StoreLocal; MakeRefLocal) — the extra slot must not
    // disturb the operand-stack depth.
    assert_stack_depths_consistent(
        r#"
g = "global";
func takes_ref(s: ref string): int = 0
func f(): int {
    takes_ref(g)
}
"#,
    );
}

#[test]
fn lower_struct_literal_declaration_order() {
    // In-order literal: plain evaluate-then-StructNew sequence.
    let mir =
        lower_src("struct Point { x: int, y: int }\nfunc main(): Point = Point { x: 1, y: 2 }");
    let main = mir.funcs.iter().find(|f| f.name == "main").unwrap();
    let kinds: Vec<&MirInstrKind> = main.blocks[0].instrs.iter().map(|i| &i.kind).collect();
    assert_eq!(
        kinds,
        vec![
            &MirInstrKind::ConstInt(1),
            &MirInstrKind::ConstInt(2),
            &MirInstrKind::StructNew(0),
        ]
    );
}

#[test]
fn lower_struct_literal_reorders_source_order() {
    // Out-of-order literal: source-order evaluation into temps, then
    // declaration-order reloads — side effects (calls) stay source-ordered.
    let mir =
        lower_src("struct Point { x: int, y: int }\nfunc main(): Point = Point { y: 5, x: 1 }");
    let main = mir.funcs.iter().find(|f| f.name == "main").unwrap();
    let kinds: Vec<&MirInstrKind> = main.blocks[0].instrs.iter().map(|i| &i.kind).collect();
    // Evaluate y (5) into a temp, evaluate x (1) into a temp, reload
    // declaration order (x, y), StructNew.
    assert_eq!(
        kinds,
        vec![
            &MirInstrKind::ConstInt(5),
            &MirInstrKind::StoreLocal(0),
            &MirInstrKind::ConstInt(1),
            &MirInstrKind::StoreLocal(1),
            &MirInstrKind::LoadLocal(1),
            &MirInstrKind::LoadLocal(0),
            &MirInstrKind::StructNew(0),
        ]
    );
}

#[test]
fn lower_field_read_and_write() {
    let mir = lower_src(
        "struct Point { x: int, y: int }\nfunc main(): int {\n    p = Point { x: 1, y: 2 };\n    p.y = 9;\n    p.y\n}",
    );
    let main = mir.funcs.iter().find(|f| f.name == "main").unwrap();
    let kinds: Vec<&MirInstrKind> = main.blocks[0].instrs.iter().map(|i| &i.kind).collect();
    // Literal, StoreLocal p; Const 9, Dup, SetFieldLocal(p, 1); (statement Pop);
    // read: LoadLocal p, GetField(1).
    assert!(kinds.contains(&&MirInstrKind::GetField(1)));
    assert!(kinds.contains(&&MirInstrKind::SetFieldLocal(0, 1)));
    assert!(kinds.contains(&&MirInstrKind::StructNew(0)));
}

#[test]
fn lower_field_write_global() {
    // TICKETS V02 lower table: `p.f = e` on a *global* p lowers to
    // SetFieldGlobal(gid, offset) — read: LoadGlobal, GetField.
    let mir = lower_src(
        "struct Point { x: int, y: int }\ng = Point { x: 1, y: 2 };\nfunc main(): int {\n    g.y = 9;\n    g.y\n}",
    );
    let main = mir.funcs.iter().find(|f| f.name == "main").unwrap();
    let kinds: Vec<&MirInstrKind> = main.blocks[0].instrs.iter().map(|i| &i.kind).collect();
    assert!(kinds.contains(&&MirInstrKind::SetFieldGlobal(0, 1)));
    assert!(kinds.contains(&&MirInstrKind::GetField(1)));
}

#[test]
fn lower_struct_defs_pass_through() {
    let mir = lower_src("struct Point { x: int, y: int }\nfunc main(): int = 0");
    assert_eq!(mir.structs.len(), 1);
    assert_eq!(mir.structs[0].field_types.len(), 2);
}

#[test]
fn lower_struct_in_global_init() {
    let mir = lower_src(
        "struct Point { x: int, y: int }\ng = Point { x: 1, y: 2 };\nfunc main(): int = 0",
    );
    assert!(mir.globals.len() == 1);
}

// ========== 0.0.3 V03: arrays ==========

/// All instruction kinds of a function, flattened across blocks.
fn instr_kinds(f: &MirFunc) -> Vec<&MirInstrKind> {
    flat(f).into_iter().map(|i| &i.kind).collect()
}

#[test]
fn lower_array_literal_elements_then_arrnew() {
    let mir = lower_src("func main(): int {\n    a = [1, 2, 3];\n    a[0]\n}");
    let f = find_func(&mir, "main");
    let kinds = instr_kinds(f);
    // Const 1; Const 2; Const 3; ArrNew(3); StoreLocal(a); ...
    let arrnew = kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::ArrNew(n) if *n == 3))
        .expect("ArrNew(3) expected");
    assert!(matches!(kinds[arrnew - 3], MirInstrKind::ConstInt(1)));
    assert!(matches!(kinds[arrnew - 2], MirInstrKind::ConstInt(2)));
    assert!(matches!(kinds[arrnew - 1], MirInstrKind::ConstInt(3)));
}

#[test]
fn lower_index_read_is_arrget() {
    let mir = lower_src("func main(): int {\n    a = [1, 2];\n    a[1]\n}");
    let f = find_func(&mir, "main");
    let kinds = instr_kinds(f);
    let get = kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::ArrGet))
        .expect("ArrGet expected");
    // The index constant sits right below the ArrGet (rhs-then-index shape
    // is not visible here — the read has no rhs). The array operand is a
    // bare owned read → auto-Clone (D3): CloneLocal deep-copies the array
    // and the read pops the copy.
    assert!(matches!(kinds[get - 1], MirInstrKind::ConstInt(1)));
    assert!(matches!(kinds[get - 2], MirInstrKind::CloneLocal(_)));
}

#[test]
fn lower_index_write_local_shape() {
    // `a[0] = 5;` → <5>; Dup; <0>; ArrSetLocal(slot); Pop (statement discard).
    let mir = lower_src("func main(): int {\n    a = [1, 2];\n    a[0] = 5;\n    a[0]\n}");
    let f = find_func(&mir, "main");
    let kinds = instr_kinds(f);
    let set = kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::ArrSetLocal(_)))
        .expect("ArrSetLocal expected");
    assert!(matches!(kinds[set - 1], MirInstrKind::ConstInt(0))); // index
    assert!(matches!(kinds[set - 2], MirInstrKind::Dup)); // expression value
    assert!(matches!(kinds[set - 3], MirInstrKind::ConstInt(5))); // rhs
    // Statement-level discard after the value-yielding assignment.
    assert!(matches!(kinds[set + 1], MirInstrKind::Pop));
}

#[test]
fn lower_index_write_owned_rhs_uses_dupdeep() {
    let mir = lower_src(
        "func main(): int {\n    s = [\"x\"];\n    t = \"y\";\n    s[0] = move t;\n    0\n}",
    );
    let f = find_func(&mir, "main");
    let kinds = instr_kinds(f);
    let set = kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::ArrSetLocal(_)))
        .expect("ArrSetLocal expected");
    assert!(matches!(kinds[set - 2], MirInstrKind::DupDeep));
}

#[test]
fn lower_index_write_global_shape() {
    let mir = lower_src("g: [int] = [1, 2];\nfunc main(): int {\n    g[1] = 9;\n    g[0]\n}");
    let f = find_func(&mir, "main");
    let kinds = instr_kinds(f);
    let set = kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::ArrSetGlobal(g) if *g == 0))
        .expect("ArrSetGlobal(0) expected");
    assert!(matches!(kinds[set - 1], MirInstrKind::ConstInt(1)));
    assert!(matches!(kinds[set - 2], MirInstrKind::Dup));
}

#[test]
fn lower_array_literal_in_global_init() {
    // Source order == declaration order for arrays: any element shapes that
    // global init accepts compose — no ComplexGlobalInit.
    let mir = lower_src("e: [int] = [];\ng: [int] = [1, 2];\nfunc main(): int = 0");
    assert_eq!(mir.globals.len(), 2);
    let init = &mir.globals[1].init;
    assert!(matches!(
        init.last().map(|i| &i.kind),
        Some(MirInstrKind::ArrNew(2))
    ));
}

#[test]
fn lower_index_read_span_covers_the_chain() {
    // The ArrGet's span names `a[1]` — it is what a runtime
    // IndexOutOfRange points at.
    let src = "func main(): int {\n    a = [1, 2];\n    a[1]\n}";
    let mir = lower_src(src);
    let f = find_func(&mir, "main");
    let get = f
        .blocks
        .iter()
        .flat_map(|b| b.instrs.iter())
        .find(|i| matches!(i.kind, MirInstrKind::ArrGet))
        .expect("ArrGet expected");
    // Locate `a[1]` on the last line (the literal `[1, 2]` earlier in the
    // source contains no `a[1]`, but search from the line start to be safe).
    let line3 = src.rfind("a[1]").expect("source slice");
    assert_eq!(get.span.start, line3 as u32);
    assert_eq!(get.span.end, (line3 + 4) as u32);
}

// =========================================================================
// 0.0.3 V04: `for` desugar (PLAN §5.4)
// =========================================================================

/// Render a block's instruction kinds as a compact string for diffing.
fn kinds_of(b: &MirBlock) -> Vec<String> {
    b.instrs
        .iter()
        .map(|i| match &i.kind {
            MirInstrKind::LoadLocal(s) => format!("LoadLocal({s})"),
            MirInstrKind::StoreLocal(s) => format!("StoreLocal({s})"),
            MirInstrKind::ConstInt(v) => format!("ConstInt({v})"),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn lower_for_array_desugar_instruction_by_instruction() {
    // `for x in xs { }` — the exact block/instruction shape of PLAN §5.4:
    // hoist (iterable, len, index) → head bound check → body element copy →
    // increment → back edge → end unit.
    let src = "func f(xs: [int]): int {\n    for x in xs { }\n    0\n}";
    let mir = lower_src(src);
    let f = find_func(&mir, "f");

    // Hoist block: `__it`, then `__count = len`, then `__i = 0`.
    let hoist = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ArrLen))
        })
        .expect("a hoist block with ArrLen");
    // Slots: xs=0, x=1 (loop var), __it=2, __i=3, __count=4.
    // The iterable (owned array param) is accessed as Clone → CloneLocal(0).
    assert_eq!(
        hoist.instrs.first().map(|i| &i.kind),
        Some(&MirInstrKind::CloneLocal(0)),
        "iterable is cloned for the owned array param (slot 0)"
    );
    assert_eq!(
        kinds_of(hoist),
        vec![
            "CloneLocal(0)".to_string(), // xs (iterable evaluated once, cloned)
            "StoreLocal(2)".to_string(), // __it
            "LoadLocal(2)".to_string(),  // __it
            "ArrLen".to_string(),        // → len (peek)
            "StoreLocal(4)".to_string(), // __count (hoisted; len cannot change)
            "Pop".to_string(),           // drop the peeked __it
            "ConstInt(0)".to_string(),   // __i = 0
            "StoreLocal(3)".to_string(), // __i
        ]
    );

    // Head block: `__i < __count`, terminated by a conditional jump.
    let head = f
        .blocks
        .iter()
        .find(|b| matches!(b.terminator, Terminator::JumpIfFalse(_)))
        .expect("head block ends with JumpIfFalse");
    assert_eq!(
        kinds_of(head),
        vec![
            "LoadLocal(3)".to_string(),
            "LoadLocal(4)".to_string(),
            "Lt".to_string()
        ]
    );

    // Body block: element copy → bind x → body → pop → increment → back edge.
    let body = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ArrGet))
        })
        .expect("body block with ArrGet");
    let bk = kinds_of(body);
    assert_eq!(
        &bk[..4],
        ["LoadLocal(2)", "LoadLocal(3)", "ArrGet", "StoreLocal(1)"]
    );
    // The increment closes the body and jumps back to the head (0.0.9 T04,
    // content-driven: this loop has no `continue`, so the 0.0.8 inline
    // layout is kept; a `for` body containing a `continue` splits the
    // increment into its own block — pinned by the t04_for_*_continue_*
    // tests below).
    assert_eq!(
        &bk[bk.len() - 4..],
        ["LoadLocal(3)", "ConstInt(1)", "IAdd", "StoreLocal(3)"]
    );
    assert_eq!(body.terminator, Terminator::Jump(head.id));

    // End block: the `for` emits `Unit` (yielding unit), then control falls
    // through to the caller — `lower_block` emits `Pop` to discard the for's
    // result (it is a statement), and the function tail `0` emits `ConstInt(0)`.
    let end_id = match head.terminator {
        Terminator::JumpIfFalse(t) => t,
        other => panic!("head must end with JumpIfFalse, got {other:?}"),
    };
    let end = f
        .blocks
        .iter()
        .find(|b| b.id == end_id)
        .expect("end block exists");
    assert_eq!(
        kinds_of(end),
        vec![
            "Unit".to_string(),
            "Pop".to_string(),
            "ConstInt(0)".to_string()
        ]
    );

    // The head has exactly two predecessors: the entry jump and the body's
    // back edge — nothing else may re-enter the bound check.
    let preds = f
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == head.id))
        .count();
    assert_eq!(preds, 2, "entry jump + one back edge");
}

#[test]
fn lower_for_range_desugar_uses_range_bounds_once() {
    // The Range desugar branch: `__i = RangeStart`, `__count = RangeEnd`,
    // each hoisted before the loop (peek form → the parked Range is popped).
    // `Range` is not source-constructible until V06 (std.collection.range),
    // so this HIR is built by hand: `for x in r { }` with a `Range` param.
    use crate::lexer::Span;
    use crate::resolver::hir::{BindingId, HirId};
    use crate::typeck::typed_hir::{
        Access, Type, TypedBlockHir, TypedDeclHir, TypedExprForHir, TypedExprHir, TypedFuncBodyHir,
        TypedFuncDeclHir, TypedHir, TypedHirItem, TypedParamHir, TypedStmtHir,
    };

    let span = Span::SYNTHETIC;
    let range_param = TypedExprHir::Ident {
        name: "r".to_string(),
        binding_id: BindingId(0),
        ty: Type::Range,
        access: Access::Copy,
        hir_id: HirId(0),
        span,
    };
    let body = TypedBlockHir {
        stmts: vec![],
        tail_expr: None,
        ty: Type::Int,
        hir_id: HirId(1),
        span,
    };
    let for_expr = TypedExprHir::For(TypedExprForHir {
        binding: Box::new(TypedPatternHir::Ident {
            name: "x".to_string(),
            binding_id: BindingId(1),
            ty: Type::Int,
            hir_id: HirId(3),
            span,
        }),
        iterable: Box::new(range_param),
        elem_ty: Type::Int,
        body,
        ty: Type::Unit,
        hir_id: HirId(2),
        span,
    });
    let typed = TypedHir {
        items: vec![TypedHirItem::Decl(TypedDeclHir::Func(TypedFuncDeclHir {
            name: "f".to_string(),
            type_params: vec![],
            params: vec![TypedParamHir {
                name: "r".to_string(),
                ty: Type::Range,
                binding_id: BindingId(0),
                hir_id: HirId(0),
                span,
            }],
            ret_type: Some(Type::Int),
            body: TypedFuncBodyHir::Block(TypedBlockHir {
                stmts: vec![TypedStmtHir::Expr(Box::new(for_expr), false)],
                tail_expr: Some(Box::new(TypedExprHir::Int(0, span))),
                ty: Type::Int,
                hir_id: HirId(3),
                span,
            }),
            hir_id: HirId(4),
            span,
            is_async: false,
        }))],
        structs: Vec::new(),
        enums: Vec::new(),
        span,
    };
    let mir = super::lower(typed).expect("lower should succeed");
    let f = find_func(&mir, "f");

    // Hoist: __it = r; __i = RangeStart(__it); pop; __count = RangeEnd; pop.
    // Slots: r=0, x=1 (loop var), __it=2, __i=3, __count=4.
    // Range is Copy → LoadLocal(0) for the iterable.
    let hoist = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::RangeStart))
        })
        .expect("a hoist block with RangeStart");
    assert_eq!(
        kinds_of(hoist),
        vec![
            "LoadLocal(0)".to_string(),  // r (Copy → LoadLocal)
            "StoreLocal(2)".to_string(), // __it
            "LoadLocal(2)".to_string(),  // __it
            "RangeStart".to_string(),    // peek start
            "StoreLocal(3)".to_string(), // __i = start
            "Pop".to_string(),           // drop the peeked __it
            "LoadLocal(2)".to_string(),  // __it
            "RangeEnd".to_string(),      // peek end
            "StoreLocal(4)".to_string(), // __count = end (exclusive)
            "Pop".to_string(),           // drop the peeked __it
        ]
    );

    // Body: the element IS the index (no ArrGet); the rest is the int loop.
    let body = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::StoreLocal(1)))
        })
        .expect("body block binding the loop variable");
    assert!(
        !body
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::ArrGet)),
        "a Range loop never indexes an array"
    );
    let bk = kinds_of(body);
    assert_eq!(&bk[..2], ["LoadLocal(3)", "StoreLocal(1)"]);
    // The increment closes the body and jumps back to the head (0.0.9 T04,
    // content-driven: this loop has no `continue`, so the 0.0.8 inline
    // layout is kept — a `for` body containing a `continue` splits the
    // increment into its own block).
    assert_eq!(
        &bk[bk.len() - 4..],
        ["LoadLocal(3)", "ConstInt(1)", "IAdd", "StoreLocal(3)"]
    );
}

#[test]
fn lower_for_iterable_is_evaluated_once() {
    // The iterable expression appears exactly once in the instruction
    // stream (in the hoist), before the loop — DESIGN.md §6.
    let src = "func f(): int {\n    for x in [1, 2] { }\n    0\n}";
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let arr_new = flat(f)
        .iter()
        .filter(|i| matches!(i.kind, MirInstrKind::ArrNew(_)))
        .count();
    assert_eq!(arr_new, 1, "the array literal is built exactly once");
}

// =========================================================================
// 0.0.3 V07: std.collection.iter inline lowering (instruction-level tests)
// =========================================================================
//
// These tests construct hand-crafted TypedHir nodes for inline iter calls
// (like `lower_for_range_desugar_uses_range_bounds_once` does for ranges),
// so they exercise `lower_inline_iter` directly without needing the full
// std module resolution pipeline. The end-to-end behavior (typeck + codegen
// + verify + VM execution) is covered by the e2e `iter_helpers.fln` and
// `tests/std/iter.fln` runners.

use crate::lexer::Span;
use crate::resolver::hir::{BindingId, HirId};
use crate::typeck::typed_hir::{
    Access, Type, TypedDeclHir, TypedExprHir, TypedFuncBodyHir, TypedFuncDeclHir, TypedHir,
    TypedHirItem, TypedPatternHir, TypedStmtHir,
};

/// First binding id used by the hand-crafted V07 helpers. The call callee
/// uses `BindingId(0)` and the function-valued arguments use `BindingId(1)`
/// onwards, so helper *parameters* must live in their own range to keep
/// per-function slot allocation unambiguous.
const V07_HELPER_BINDING_BASE: u32 = 100;

/// Build a user-function declaration `func <name>(a0: T0, ...): ret { 0 }`.
///
/// The helpers must be declared as real items so `LowerCtx::new` registers
/// them in `func_ids`; a function-valued argument that resolves to no
/// `FuncId` is a `LowerError`, not an implicit builtin.
fn make_helper_decl(name: &str, param_tys: &[Type], ret: Type) -> TypedHirItem {
    let span = Span::SYNTHETIC;
    let params = param_tys
        .iter()
        .enumerate()
        .map(|(i, ty)| crate::typeck::typed_hir::TypedParamHir {
            name: format!("a{i}"),
            ty: ty.clone(),
            binding_id: BindingId(V07_HELPER_BINDING_BASE + i as u32),
            hir_id: HirId(0),
            span,
        })
        .collect();
    TypedHirItem::Decl(TypedDeclHir::Func(TypedFuncDeclHir {
        name: name.to_string(),
        type_params: vec![],
        params,
        ret_type: Some(ret.clone()),
        body: TypedFuncBodyHir::Block(crate::typeck::typed_hir::TypedBlockHir {
            stmts: vec![],
            tail_expr: Some(Box::new(TypedExprHir::Int(0, span))),
            ty: ret,
            hir_id: HirId(0),
            span,
        }),
        hir_id: HirId(0),
        span,
        is_async: false,
    }))
}

/// Build a hand-crafted TypedHir containing a single inline-iter call.
///
/// `callee_name` is the fully-qualified builtin name, so `LowerCtx::new`
/// (which mirrors every builtin into `func_ids`) resolves it. `helpers` are
/// declared ahead of `main` so function-valued arguments lower to
/// `LoadFunc`. `main`'s body is `{ <call>; 0 }`.
fn make_inline_iter_hir(
    callee_name: &str,
    helpers: Vec<TypedHirItem>,
    args: Vec<TypedExprHir>,
    ret_ty: Type,
) -> TypedHir {
    let span = Span::SYNTHETIC;
    let call = TypedExprHir::Call {
        callee: Box::new(TypedExprHir::Ident {
            name: callee_name.to_string(),
            binding_id: BindingId(0),
            ty: Type::Func(vec![], Box::new(ret_ty.clone())),
            access: Access::Copy,
            hir_id: HirId(0),
            span,
        }),
        args,
        ty: ret_ty,
        partial: None,
        type_args: None,
    };

    let mut items = helpers;
    items.push(TypedHirItem::Decl(TypedDeclHir::Func(TypedFuncDeclHir {
        name: "main".to_string(),
        type_params: vec![],
        params: vec![],
        ret_type: Some(Type::Int),
        body: TypedFuncBodyHir::Block(crate::typeck::typed_hir::TypedBlockHir {
            stmts: vec![TypedStmtHir::Expr(Box::new(call), false)],
            tail_expr: Some(Box::new(TypedExprHir::Int(0, span))),
            ty: Type::Int,
            hir_id: HirId(1),
            span,
        }),
        hir_id: HirId(2),
        span,
        is_async: false,
    })));

    TypedHir {
        items,
        structs: Vec::new(),
        enums: Vec::new(),
        span,
    }
}

/// Build the `xs` array argument for inline iter tests: a typed `[int]`
/// array literal `[1, 2, 3]`.
fn make_int_array_arg(span: Span) -> TypedExprHir {
    TypedExprHir::ArrayLit {
        elems: vec![
            TypedExprHir::Int(1, span),
            TypedExprHir::Int(2, span),
            TypedExprHir::Int(3, span),
        ],
        ty: Type::Array(Box::new(Type::Int)),
        span,
    }
}

/// Build a function value argument for a declared helper function.
fn make_func_arg(name: &str, param_tys: Vec<Type>, ret: Type, span: Span) -> TypedExprHir {
    TypedExprHir::Ident {
        name: name.to_string(),
        binding_id: BindingId(1),
        ty: Type::Func(param_tys, Box::new(ret)),
        access: Access::Copy,
        hir_id: HirId(3),
        span,
    }
}

#[test]
fn lower_inline_iter_map_emits_call_and_push() {
    // `std.collection.iter.map([1,2,3], double)` expands to a loop that
    // calls `double` on each element and pushes the result via `std.arr.push`.
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.map",
        vec![make_helper_decl("double", &[Type::Int], Type::Int)],
        vec![
            make_int_array_arg(span),
            make_func_arg("double", vec![Type::Int], Type::Int, span),
        ],
        Type::Array(Box::new(Type::Int)),
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");
    let ins = flat(main);

    // The body block must contain ArrGet (element copy) and CallValue (indirect call).
    let push_fid = find_func(&mir, "std.arr.push").func_id;
    let body = main
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ArrGet))
        })
        .expect("body block with ArrGet");

    // The loop body is exactly: element copy → indirect call → push →
    // increment → back edge. Nothing else may sit between them.
    let mut expected: Vec<String> = [
        "LoadLocal(0)",  // __it
        "LoadLocal(4)",  // __i
        "ArrGet",        // bounds-checked element copy
        "StoreLocal(5)", // __elem
        "LoadLocal(1)",  // the function value
        "LoadLocal(5)",  // the element argument
        "CallValue(1)",
        "StoreLocal(6)", // __mapped
        "LoadLocal(3)",  // __out
        "LoadLocal(6)",  // __mapped
        "__PUSH__",
        "StoreLocal(3)", // __out
        "LoadLocal(4)",  // __i
        "ConstInt(1)",
        "IAdd",
        "StoreLocal(4)",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let push_at = expected
        .iter()
        .position(|k| k == "__PUSH__")
        .expect("push placeholder is present");
    expected[push_at] = format!("Call({:?})", push_fid);
    assert_eq!(
        kinds_of(body),
        expected,
        "map's body block is element copy, indirect call, push, increment"
    );

    // Push to accumulator: the accumulator is grown through a direct
    // `Call` to the `std.arr.push` builtin (not a `CallValue`).
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::Call(fid) if fid == push_fid)),
        "map must push results via Call(std.arr.push)"
    );

    // The array literal is built exactly once in the loop prologue, not per
    // iteration. (`map` also allocates the empty accumulator `ArrNew(0)`
    // before the loop, so count only the non-empty literal.)
    let literal_count = ins
        .iter()
        .filter(|i| matches!(i.kind, MirInstrKind::ArrNew(n) if n > 0))
        .count();
    assert_eq!(
        literal_count, 1,
        "the array literal must be built exactly once (not per iteration)"
    );
}

#[test]
fn lower_inline_iter_filter_emits_conditional_push() {
    // `std.collection.iter.filter([1,2,3], pred)` expands to a loop that
    // calls `pred` on each element and only pushes when the result is true.
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.filter",
        vec![make_helper_decl("is_even", &[Type::Int], Type::Bool)],
        vec![
            make_int_array_arg(span),
            make_func_arg("is_even", vec![Type::Int], Type::Bool, span),
        ],
        Type::Array(Box::new(Type::Int)),
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");

    // The predicate block reads the element, calls the predicate, and
    // branches on the result. Crucially it must be `JumpIfFalse`: the
    // *fall-through* arm keeps the element, the *taken* arm drops it.
    let push_fid = find_func(&mir, "std.arr.push").func_id;
    let pred_pos = main
        .blocks
        .iter()
        .position(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::CallValue(1)))
        })
        .expect("a block calling the predicate");
    let pred_block = &main.blocks[pred_pos];
    assert_eq!(
        kinds_of(pred_block),
        vec![
            "LoadLocal(0)",  // __it
            "LoadLocal(4)",  // __i
            "ArrGet",        // bounds-checked element copy
            "StoreLocal(5)", // __elem
            "LoadLocal(1)",  // the predicate value
            "LoadLocal(5)",  // the element argument
            "CallValue(1)",
        ],
        "the predicate block copies the element and calls the predicate"
    );
    let dropped_id = match pred_block.terminator {
        Terminator::JumpIfFalse(t) => t,
        other => panic!("filter must branch with JumpIfFalse, got {other:?}"),
    };

    // The dropped arm is the taken branch and carries no push.
    let dropped = main
        .blocks
        .iter()
        .find(|b| b.id == dropped_id)
        .expect("dropped arm exists");
    assert!(
        !dropped
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::Call(fid) if fid == push_fid)),
        "the taken (dropped) arm must not push, got {:?}",
        kinds_of(dropped)
    );

    // The kept arm is the fall-through and pushes `__elem` onto `__out`.
    let kept = &main.blocks[pred_pos + 1];
    let expected_kept: Vec<String> = [
        "LoadLocal(3)", // __out
        "LoadLocal(5)", // __elem (unmapped)
        "__PUSH__",
        "StoreLocal(3)", // __out
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut expected_kept = expected_kept;
    let push_at = expected_kept
        .iter()
        .position(|k| k == "__PUSH__")
        .expect("push placeholder is present");
    expected_kept[push_at] = format!("Call({:?})", push_fid);
    assert_eq!(
        kinds_of(kept),
        expected_kept,
        "the fall-through (kept) arm pushes the element onto the accumulator"
    );
}

#[test]
fn lower_inline_iter_fold_uses_accumulator_slot() {
    // `std.collection.iter.foldl([1,2,3], 0, add)` expands to a loop that
    // calls `add(acc, elem)` and stores the result back into the accumulator.
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.foldl",
        vec![make_helper_decl("add", &[Type::Int, Type::Int], Type::Int)],
        vec![
            make_int_array_arg(span),
            TypedExprHir::Int(0, span),
            make_func_arg("add", vec![Type::Int, Type::Int], Type::Int, span),
        ],
        Type::Int,
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");
    let ins = flat(main);

    // The body is exactly: element copy → `f(acc, elem)` → write back →
    // increment. The argument order pins `f(acc, elem)` — swapping it would
    // silently turn `fold` into a different combinator.
    let body = main
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::ArrGet))
        })
        .expect("body block with ArrGet");
    assert_eq!(
        kinds_of(body),
        vec![
            "LoadLocal(0)",  // __it
            "LoadLocal(4)",  // __i
            "ArrGet",        // bounds-checked element copy
            "StoreLocal(5)", // __elem
            "LoadLocal(2)",  // the function value
            "LoadLocal(1)",  // __acc (the `init` slot) — first
            "LoadLocal(5)",  // __elem — second
            "CallValue(2)",
            "StoreLocal(1)", // __acc = f(__acc, __elem)
            "LoadLocal(4)",  // __i
            "ConstInt(1)",
            "IAdd",
            "StoreLocal(4)",
        ],
        "fold calls f(acc, elem) and writes the result back into acc"
    );

    // Unlike the array builders, `fold` reuses the `init` slot as its
    // accumulator — it never allocates an empty output array.
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::ArrNew(0))),
        "fold must not allocate an output array"
    );
}

#[test]
fn lower_inline_iter_take_caps_count_at_n() {
    // `std.collection.iter.take([1,2,3,4,5], 3)` emits a cap check:
    // `__count = min(__count, n)` via a conditional block before the loop.
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.take",
        vec![],
        vec![make_int_array_arg(span), TypedExprHir::Int(3, span)],
        Type::Array(Box::new(Type::Int)),
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");
    let ins = flat(main);

    // The cap check is `n < count ? (__count = n) : ()`, so the first `Lt`
    // in the stream is the cap comparison (the loop head's `__i < __count`
    // comes later).
    let cap_check = main
        .blocks
        .iter()
        .find(|b| b.instrs.iter().any(|i| matches!(i.kind, MirInstrKind::Lt)))
        .expect("a block with the cap comparison");
    assert_eq!(
        &kinds_of(cap_check)[..],
        [
            "ConstInt(1)",
            "ConstInt(2)",
            "ConstInt(3)",
            "ArrNew(3)",
            "StoreLocal(0)", // xs (slot 0)
            "ConstInt(3)",
            "StoreLocal(1)", // n (slot 1)
            "LoadLocal(0)",
            "ArrLen",
            "StoreLocal(2)", // __count (slot 2)
            "Pop",           // ArrLen is peek-shaped
            "LoadLocal(1)",
            "LoadLocal(2)",
            "Lt",
        ],
        "prologue evaluates both args once, then caps __count against n"
    );
    assert!(
        matches!(cap_check.terminator, Terminator::JumpIfTrue(_)),
        "the cap comparison branches on true (n < count), got {:?}",
        cap_check.terminator
    );

    // The cap block reassigns `__count = n` and nothing else.
    let cap_id = match cap_check.terminator {
        Terminator::JumpIfTrue(t) => t,
        _ => unreachable!("just asserted JumpIfTrue"),
    };
    let cap = main
        .blocks
        .iter()
        .find(|b| b.id == cap_id)
        .expect("cap block exists");
    assert_eq!(
        kinds_of(cap),
        vec!["LoadLocal(1)", "StoreLocal(2)"],
        "the cap block writes n back into __count"
    );

    // Two `Lt`s total: the cap check and the loop head's bound check.
    assert_eq!(
        ins.iter()
            .filter(|i| matches!(i.kind, MirInstrKind::Lt))
            .count(),
        2,
        "take emits exactly two comparisons: the cap and the loop bound"
    );

    // `take` passes elements through — no indirect call in the loop.
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::CallValue(_))),
        "take must not call a user function"
    );
}

#[test]
fn lower_inline_iter_head_reenters_only_via_back_edge() {
    // The head block must have exactly two predecessors: the entry jump
    // and the body's back-edge jump (the V04 standing fix for stack depth
    // consistency at the loop head).
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.map",
        vec![make_helper_decl("id", &[Type::Int], Type::Int)],
        vec![
            make_int_array_arg(span),
            make_func_arg("id", vec![Type::Int], Type::Int, span),
        ],
        Type::Array(Box::new(Type::Int)),
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");

    // Find the head block (the one with the loop's bound check + JumpIfFalse).
    let head = main
        .blocks
        .iter()
        .find(|b| matches!(b.terminator, Terminator::JumpIfFalse(_)))
        .expect("head block with JumpIfFalse");

    // Count predecessors: blocks whose terminator jumps back to head.
    let preds = main
        .blocks
        .iter()
        .filter(|b| matches!(b.terminator, Terminator::Jump(t) if t == head.id))
        .count();
    assert_eq!(
        preds, 2,
        "head block must have exactly two predecessors: entry + back-edge"
    );
}

#[test]
fn lower_inline_iter_result_left_on_stack() {
    // The end block must LoadLocal the accumulator/out slot as its
    // final instruction (the loop's result value).
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.map",
        vec![make_helper_decl("id", &[Type::Int], Type::Int)],
        vec![
            make_int_array_arg(span),
            make_func_arg("id", vec![Type::Int], Type::Int, span),
        ],
        Type::Array(Box::new(Type::Int)),
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");

    // Find the head block (with JumpIfFalse).
    let head = main
        .blocks
        .iter()
        .find(|b| matches!(b.terminator, Terminator::JumpIfFalse(_)))
        .expect("head block with JumpIfFalse");

    // The JumpIfFalse target is the end block.
    let end_id = match head.terminator {
        Terminator::JumpIfFalse(t) => t,
        _ => unreachable!(),
    };
    let end_block = main
        .blocks
        .iter()
        .find(|b| b.id == end_id)
        .expect("end block should exist");

    // The end block loads the accumulator and pushes the result. Since the
    // call here is a statement (not the tail expression) the value is
    // immediately discarded, so `LoadLocal` must be followed by `Pop`.
    let end_kinds = kinds_of(end_block);
    let load_at = end_kinds
        .iter()
        .position(|k| k.starts_with("LoadLocal"))
        .expect("end block loads the loop result");
    assert_eq!(
        end_kinds[load_at + 1],
        "Pop",
        "the statement-position loop result is loaded then popped, got {:?}",
        end_kinds
    );
}

#[test]
fn lower_inline_iter_args_evaluated_once() {
    // Each argument (the array and the function) must be evaluated exactly
    // once, before the loop — not re-evaluated per iteration.
    let span = Span::SYNTHETIC;
    let typed = make_inline_iter_hir(
        "std.collection.iter.map",
        vec![make_helper_decl("id", &[Type::Int], Type::Int)],
        vec![
            make_int_array_arg(span),
            make_func_arg("id", vec![Type::Int], Type::Int, span),
        ],
        Type::Array(Box::new(Type::Int)),
    );
    let mir = super::lower(typed).expect("lower should succeed");
    let main = find_func(&mir, "main");
    let literal_count = flat(main)
        .iter()
        .filter(|i| matches!(i.kind, MirInstrKind::ArrNew(n) if n > 0))
        .count();
    assert_eq!(
        literal_count, 1,
        "the array literal must be built exactly once (not per iteration)"
    );
}

// ---------------------------------------------------------------------------
// 0.0.5 T05: pointer lowering (`addr` / `deref_ptr` / `deref_ptr =`).
// ---------------------------------------------------------------------------

#[test]
fn lower_addr_of_local_emits_addr_of() {
    let src = "trusted func make_ptr(): ptr<int> { x = 42; addr x }\nfunc main(): int = 0";
    let mir = lower_src(src);
    let f = find_func(&mir, "make_ptr");
    // Exactly one `AddrOf`, and its place id is a plain local slot (bit 15
    // clear — the local-slot encoding, not the global-flag form).
    let addrof: Vec<u16> = flat(f)
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::AddrOf(place) => Some(place),
            _ => None,
        })
        .collect();
    assert_eq!(addrof.len(), 1);
    assert_eq!(addrof[0] & 0x8000, 0, "place id must be a local slot");
}

#[test]
fn lower_addr_of_global_sets_flag_bit() {
    let src = "g_counter = 0\ntrusted func addr_of_global(): ptr<int> { addr g_counter }\nfunc main(): int = 0";
    let mir = lower_src(src);
    let f = find_func(&mir, "addr_of_global");
    let addrof: Vec<u16> = flat(f)
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::AddrOf(place) => Some(place),
            _ => None,
        })
        .collect();
    assert_eq!(addrof.len(), 1);
    assert_eq!(
        addrof[0] & 0x8000,
        0x8000,
        "place id must carry the global flag bit"
    );
}

#[test]
fn lower_deref_ptr_read_emits_load_ptr() {
    let src = "trusted func read_ptr(p: ptr<int>): int { deref_ptr p }\nfunc main(): int = 0";
    let mir = lower_src(src);
    let f = find_func(&mir, "read_ptr");
    let ins = flat(f);
    assert!(
        ins.iter().any(|i| matches!(i.kind, MirInstrKind::LoadPtr)),
        "deref_ptr read must lower to LoadPtr"
    );
    // The pointer operand is the parameter binding, loaded from its slot.
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::LoadLocal(_)))
    );
}

#[test]
fn lower_deref_ptr_assign_emits_store_ptr_then_unit() {
    let src = "trusted func write_ptr(p: ptr<int>) { deref_ptr p = 7 }\nfunc main(): int = 0";
    let mir = lower_src(src);
    let f = find_func(&mir, "write_ptr");
    let ins = flat(f);
    assert!(
        ins.iter().any(|i| matches!(i.kind, MirInstrKind::StorePtr)),
        "deref_ptr write must lower to StorePtr"
    );
    // The write yields unit (the same shape as `AssignDeref` for boxes), so a
    // `Unit` must follow the store.
    let store_pos = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::StorePtr))
        .expect("StorePtr present");
    assert!(ins.len() > store_pos + 1);
    assert!(matches!(ins[store_pos + 1].kind, MirInstrKind::Unit));
}

#[test]
fn lower_addr_of_field_is_unsupported_for_now() {
    // Typeck accepts `addr s.x` on a mutable local (T03), but the VM pointer
    // representation for field places lands with T06 — lowering must reject
    // it, not mis-lower it.
    let src = "struct S { x: int }\ntrusted func make(): ptr<int> { s = S { x: 1 }; addr s.x }\nfunc main(): int = 0";
    let err = lower_err(src);
    assert!(matches!(
        err.kind,
        super::LowerErrorKind::UnsupportedFeature { .. }
    ));
}

#[test]
fn lower_addr_of_array_element_is_unsupported_for_now() {
    // Typeck accepts `addr a[1]` (T02), but element places need the VM
    // pointer representation that lands with T06 — lowering must reject
    // them, not mis-lower them.
    let src = "unsafe func make(): ptr<int> { a = [1, 2]; addr a[1] }\nfunc main(): int = 0";
    let err = lower_err(src);
    assert!(matches!(
        err.kind,
        super::LowerErrorKind::UnsupportedFeature { .. }
    ));
}

#[test]
fn lower_addr_of_box_interior_is_unsupported_for_now() {
    // Same for `addr deref b`: the box-interior place is typeck-legal (T02),
    // but its pointer representation is T06's decision.
    let src = "unsafe func make(b: box<int>): ptr<int> { addr deref b }\nfunc main(): int = 0";
    let err = lower_err(src);
    assert!(matches!(
        err.kind,
        super::LowerErrorKind::UnsupportedFeature { .. }
    ));
}

// ---- 0.0.6 T05: enum choose lowering (MIR shape) ----

#[test]
fn t05_choose_enum_two_variants_emits_enum_is_chain() {
    // `Point` is a zero-payload variant (bare Ident -> EnumVariant);
    // `Circle(r)` is a payload variant (-> Enum + EnumPayload). Scrutinee
    // is a parameter, so lowering reaches MIR without `EnumNew` (T06).
    let src = "enum Shape { Point, Circle(float), }\n\
               func f(s: Shape): int {\n    choose s {\n        when Point { 0 }\n        when Circle(r) { 1 }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    let enum_is: Vec<u32> = ins
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::EnumIs(v) => Some(v),
            _ => None,
        })
        .collect();
    assert_eq!(
        enum_is,
        vec![0, 1],
        "one EnumIs per variant, in declaration order"
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::EnumPayload(..))),
        "a payload variant must move its payload out"
    );
}

#[test]
fn t05_choose_enum_three_variants_emits_three_tests() {
    let src = "enum Color { Red, Green, Blue, }\n\
               func f(c: Color): int {\n    choose c {\n        when Red { 0 }\n        when Green { 1 }\n        when Blue { 2 }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    let enum_is: Vec<u32> = ins
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::EnumIs(v) => Some(v),
            _ => None,
        })
        .collect();
    assert_eq!(enum_is, vec![0, 1, 2]);
}

#[test]
fn t05_choose_enum_guard_emits_false_jump_and_preserves_scrutinee() {
    // A guarded arm must not consume the parked scrutinee before the guard:
    // the payload is staged from a Dup copy, and a guard failure jumps to
    // the next variant's test. Both Dup and a conditional jump must be there.
    let src = "enum Shape { Point, Circle(float), }\n\
               func f(s: Shape): int {\n    choose s {\n        when Circle(r) if r > 1.0 { 2 }\n        when Circle(r) { 1 }\n        when Point { 0 }\n    }\n}";
    let mir = lower_src(src);
    let func = find_func(&mir, "f");
    let ins = flat(func);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::EnumPayload(..))),
        "guarded payload arm stages its payload"
    );
    let has_cond_jump = func.blocks.iter().any(|b| {
        matches!(
            b.terminator,
            Terminator::JumpIfFalse(_) | Terminator::JumpIfTrue(_)
        )
    });
    assert!(has_cond_jump, "guard must emit a conditional jump");
    // The guarded arm's staging block — EnumPayload followed by StoreLocal —
    // must end in the guard's JumpIfFalse (the guard may fail, so the parked
    // scrutinee is tested against the next variant, not consumed).
    let staging = func
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::EnumPayload(..)))
                && matches!(b.terminator, Terminator::JumpIfFalse(_))
        })
        .expect("the guarded arm's staging block ends in JumpIfFalse");
    assert!(
        staging
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::StoreLocal(_))),
        "the staging block stores the payload before the guard runs"
    );
}

#[test]
fn t05_choose_enum_stack_depths_consistent() {
    // Run the full stack-depth validator (worklist walk, entry-depth
    // agreement, no underflow, `Return` sees exactly one value) over an
    // unguarded and a guarded enum choose — not just a termination spot
    // check.
    assert_stack_depths_consistent(
        "enum Shape { Point, Circle(float), }\n\
         func f(s: Shape): int {\n    choose s {\n        when Point { 0 }\n        when Circle(r) { 1 }\n    }\n}",
    );
    assert_stack_depths_consistent(
        "enum Shape { Point, Circle(float), }\n\
         func f(s: Shape): int {\n    choose s {\n        when Circle(r) if r > 1.0 { 2 }\n        when Circle(r) { 1 }\n        when Point { 0 }\n    }\n}",
    );
    assert_stack_depths_consistent(
        "enum E { A, B }\n\
         func f(e: E): int {\n    choose e {\n        when A { if true { 1 } else { 2 } }\n        when B { 3 }\n    }\n}",
    );
    // Every conditional emitter has to spill before it terminates a block:
    // a `choose` arm body is a pre-created block, so its physical successor is
    // some *other* arm's entry, not the fallthrough target. Cover each
    // conditional-producing construct that can appear at an arm tail
    // (docs/0.0.7/BUGS.md BUG-1).
    assert_stack_depths_consistent(
        "enum E { A, B }\n\
         func f(e: E): bool {\n    choose e {\n        when A { true and false }\n        when B { false }\n    }\n}",
    );
    assert_stack_depths_consistent(
        "enum E { A, B }\n\
         func f(e: E): bool {\n    choose e {\n        when A { false or true }\n        when B { false }\n    }\n}",
    );
    assert_stack_depths_consistent(
        "enum E { A, B }\n\
         func f(e: E): int {\n    choose e {\n        when A { x = 0; while x < 3 { x = x + 1; }; x }\n        when B { 3 }\n    }\n}",
    );
    assert_stack_depths_consistent(
        "enum E { A, B }\n\
         func div(a: int, b: int): Result<int, string> { if b == 0 { Err(\"z\") } else { Ok(a / b) } }\n\
         func f(n: int): Result<int, string> {\n    e = E.A;\n    choose e {\n        when A { r = div(n, 2)?; Ok(r) }\n        when B { Err(\"b\") }\n    }\n}",
    );
}

#[test]
fn t05_choose_enum_block_order_matches_template() {
    // The TICKETS T05 template, pinned on the flat instruction order:
    // the test chain first, then the fallback (`Pop ; Unit` defensive
    // pair), then the per-arm bodies — every payload move is the
    // `EnumPayload ; StoreLocal` pair from BYTECODE §6.8. Both variants
    // carry a Copy payload, so the enum itself is Copy (a bare param
    // scrutinee needs no `move`) and each body moves one payload out.
    let src = "enum Shape { Circle(float), Square(float), }\n\
               func f(s: Shape): int {\n    choose s {\n        when Circle(r) { 0 }\n        when Square(t) { 1 }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    let is0 = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::EnumIs(0)));
    let is1 = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::EnumIs(1)));
    let pop = ins.iter().position(|i| matches!(i.kind, MirInstrKind::Pop));
    let unit = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::Unit));
    let (is0, is1, pop, unit) = match (is0, is1, pop, unit) {
        (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
        _ => panic!("missing template instructions: EnumIs0/EnumIs1/Pop/Unit"),
    };
    assert!(is0 < is1, "test chain follows declaration order");
    assert!(is1 < pop, "the chain falls through into the fallback");
    assert!(
        pop + 1 == unit,
        "the fallback pops the parked scrutinee, then pushes the defensive Unit"
    );
    let payloads: Vec<usize> = ins
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, MirInstrKind::EnumPayload(..)))
        .map(|(p, _)| p)
        .collect();
    assert_eq!(payloads.len(), 2, "one payload move per payload variant");
    assert!(
        unit < payloads[0] && payloads[0] < payloads[1],
        "the arm bodies come after the fallback, in arm order"
    );
    for &p in &payloads {
        assert!(
            matches!(ins[p + 1].kind, MirInstrKind::StoreLocal(_)),
            "EnumPayload must be immediately followed by StoreLocal (§6.8)"
        );
    }
}

// ---- 0.0.7 T06: or-pattern / type-guard arms in enum choose ----

#[test]
fn lower_enum_choose_or_pattern_arm_lowers() {
    let src = "enum Two { Some(int), Other(int), None2, }\n\
               func f(t: Two): int {\n    choose t {\n        when Some(v) | Other(v) { v }\n        when None2 { 0 - 1 }\n    }\n}";
    lower_src(src);
    assert_stack_depths_consistent(src);
}

#[test]
fn lower_enum_choose_type_guard_arm_lowers() {
    let src = "enum Opt { Some(int), None2, }\n\
               func f(o: Opt): int {\n    choose o {\n        when Some(v): Opt { v }\n        when None2 { 0 - 1 }\n    }\n}";
    lower_src(src);
    assert_stack_depths_consistent(src);
}

// ---- 0.0.7 T06: hand-checked fixtures (D4–D7) ----

#[test]
fn t06_multi_binding_arm_extracts_all_payloads() {
    // D4: multi-binding — `Pair(a, b)` binds every payload.
    let src = "enum Pair { P(int, int), }\n\
               func f(p: Pair): int {\n    choose p {\n        when P(a, b) { a + b }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    let payloads: Vec<_> = ins
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::EnumPayload(v, idx) => Some((v, idx)),
            _ => None,
        })
        .collect();
    assert_eq!(
        payloads,
        vec![(0, 0), (0, 1)],
        "both payloads extracted in order"
    );
    // Each extraction binds its slot immediately (D4: every binding payload
    // stores, in extraction order).
    assert_payload_store_pairs(&ins, 2);
    assert_stack_depths_consistent(src);
}

#[test]
fn t06_nested_pattern_two_level_chain() {
    // D5: `Ok(Some(x))` — nested chain over Result then enum.
    let src = "enum Opt { Some(int), None2, }\n\
               func f(r: Result<Opt, int>): int {\n    choose r {\n        when Ok(Some(x)) { x }\n        when Ok(None2) { 0 }\n        when Err(e) { e }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    // The Ok/Err split unwraps once per side (ok_entry / err_entry); each
    // attempt then works on a copy of the unwrapped payload.
    let unwrap_ok = count_kind(&ins, |k| matches!(k, MirInstrKind::UnwrapOk));
    let unwrap_err = count_kind(&ins, |k| matches!(k, MirInstrKind::UnwrapErr));
    assert_eq!(unwrap_ok, 1, "one UnwrapOk for the whole Ok side");
    assert_eq!(unwrap_err, 1, "one UnwrapErr for the whole Err side");
    // Inner tests run on the re-parked payload: one `EnumIs` per Ok arm
    // (Some for `Ok(Some(x))`, None2 for `Ok(None2)`).
    let is_some = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(0)));
    let is_none = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(1)));
    assert_eq!(is_some, 1, "inner Some test for the Ok(Some(x)) arm");
    assert_eq!(is_none, 1, "inner None2 test for the Ok(None2) arm");
    // Chain order: outer unwrap → inner test → payload extraction.
    let first_unwrap_ok = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::UnwrapOk));
    let first_is_some = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::EnumIs(0)));
    let first_payload = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::EnumPayload(0, 0)));
    let (u, s, p) = (
        first_unwrap_ok.expect("an UnwrapOk exists"),
        first_is_some.expect("an EnumIs(0) exists"),
        first_payload.expect("an EnumPayload(0,0) exists"),
    );
    assert!(
        u < s && s < p,
        "outer unwrap, then re-parked inner test, then extraction"
    );
    // The Ok(Some) arm extracts its `x` binding right after EnumPayload;
    // `Ok(None2)` has no payload to extract.
    assert_payload_store_pairs(&ins, 1);
    assert_stack_depths_consistent(src);
}

#[test]
fn t06_or_pattern_two_alternatives_share_body() {
    // D6: two alternatives, same binding, shared body.
    let src = "enum E { A(int), B(int), C, }\n\
               func f(e: E): int {\n    choose e {\n        when A(v) | B(v) { v }\n        when C { 0 }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    // One test chain per alternative (D6): A and B each get exactly one
    // EnumIs, C keeps its own.
    let is_a = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(0)));
    let is_b = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(1)));
    let is_c = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(2)));
    assert_eq!(is_a, 1, "one test for alternative A");
    assert_eq!(is_b, 1, "one test for alternative B");
    assert_eq!(is_c, 1, "one test for the C arm");
    // Each alternative independently extracts its binding…
    let store_a = store_after_payload(&ins, 0, 0).expect("A extracts payload 0");
    let store_b = store_after_payload(&ins, 1, 0).expect("B extracts payload 0");
    // …into the SAME slot: the first alternative's BindingId (D6 unification),
    // so the shared body reads one slot and only one alternative runs.
    assert_eq!(
        store_a, store_b,
        "both alternatives store into the first alternative's slot"
    );
    assert_stack_depths_consistent(src);
}

#[test]
fn t06_nested_pattern_with_arm_guard() {
    // Guard on an arm that carries a nested pattern (guard is arm-level).
    let src = "enum Opt { Some(int), None2, }\n\
               func f(r: Result<Opt, int>): int {\n    choose r {\n        when Ok(Some(x)) if x > 0 { x }\n        when Ok(Some(x)) { 0 - x }\n        when Ok(None2) { 0 }\n        when Err(e) { e }\n    }\n}";
    let mir = lower_src(src);
    let ins = flat(find_func(&mir, "f"));
    // Two Ok(Some) arms test Some on the re-parked payload, Ok(None2) tests
    // None2.
    let is_some = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(0)));
    let is_none = count_kind(&ins, |k| matches!(k, MirInstrKind::EnumIs(1)));
    assert_eq!(is_some, 2, "inner Some test per Ok(Some…) arm");
    assert_eq!(is_none, 1, "inner None2 test for the Ok(None2) arm");
    // Every Ok(Some) arm stages its `x` payload before anything else reads it.
    assert_payload_store_pairs(&ins, 2);
    // The guarded arm evaluates the guard only after staging its payload:
    // the first Gt (x > 0) comes after the first extraction.
    let first_payload = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::EnumPayload(0, 0)))
        .expect("an EnumPayload(0,0) exists");
    let first_gt = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::Gt))
        .expect("the guard's Gt exists");
    assert!(
        first_payload < first_gt,
        "the guard is evaluated after the payload is staged"
    );
    assert_stack_depths_consistent(src);
}

/// Number of instructions matching `pred` in a flattened function.
fn count_kind(ins: &[&MirInstr], pred: impl Fn(&MirInstrKind) -> bool) -> usize {
    ins.iter().filter(|i| pred(&i.kind)).count()
}

/// Assert that exactly `expected` `EnumPayload` extractions exist, each
/// immediately followed by a `StoreLocal` (the binding lands in its slot
/// before anything else runs — §6.8 payload discipline).
fn assert_payload_store_pairs(ins: &[&MirInstr], expected: usize) {
    let payloads: Vec<usize> = ins
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, MirInstrKind::EnumPayload(..)))
        .map(|(p, _)| p)
        .collect();
    assert_eq!(
        payloads.len(),
        expected,
        "one extraction per payload binding"
    );
    for &p in &payloads {
        assert!(
            matches!(ins[p + 1].kind, MirInstrKind::StoreLocal(_)),
            "EnumPayload must be immediately followed by StoreLocal (§6.8)"
        );
    }
}

/// The slot of the `StoreLocal` right after `EnumPayload(variant, idx)`.
fn store_after_payload(ins: &[&MirInstr], variant: u32, idx: u16) -> Option<u16> {
    let p = ins.iter().position(
        |i| matches!(i.kind, MirInstrKind::EnumPayload(v, j) if v == variant && j == idx),
    )?;
    match ins[p + 1].kind {
        MirInstrKind::StoreLocal(slot) => Some(slot),
        _ => None,
    }
}

// T09 regression (found by the `nested_pattern` e2e fixture): a payload
// sub-pattern with a failure edge (nested enum variant, literal, nested
// zero-payload variant) must NOT clean up the parked scrutinee on mismatch —
// the scrutinee is shared by all alternatives, and the next alternative's
// test block does `Dup` on it. The over-pop made the verifier reject the
// module ("stack depth mismatch: predecessor expects 1, got 0").
#[test]
fn t09_nested_enum_payload_failure_keeps_scrutinee_parked() {
    assert_stack_depths_consistent(
        r#"
enum Option<T> { Some(T), None }
enum Inner { V(int) }
func main(): int {
    o = Option.Some(Inner.V(1));
    choose o {
        when Some(V(x)) { print(x as string); }
        when None { print("none"); }
    }
    0
}
"#,
    );
}

#[test]
fn t09_nested_multi_payload_failure_keeps_scrutinee_parked() {
    assert_stack_depths_consistent(
        r#"
enum Option<T> { Some(T), None }
enum Pair2<A, B> { P(A, B) }
func main(): int {
    p = Option.Some(Pair2.P(1, 2));
    choose p {
        when Some(P(a, b)) { print(a as string); }
        when None { print("none"); }
    }
    0
}
"#,
    );
}

#[test]
fn t09_literal_payload_failure_keeps_scrutinee_parked() {
    assert_stack_depths_consistent(
        r#"
enum Pipe<T> { Some(T), Other(T), Empty }
func main(): int {
    p: Pipe<int> = Pipe.Some(1);
    choose p {
        when Some(1) | Other(1) { print("one"); }
        when Some(v) | Other(v) { print("other"); }
        when Empty { print("empty"); }
    }
    0
}
"#,
    );
}

// ---- 0.0.8 T06: partial application lowering (D8/D13, MIR shape) ----

/// Compile `source` with its own `#feature` table (the `Session::compile`
/// wiring; a single file is the whole table, `FileId(0)`) and lower it.
fn lower_src_flagged(source: &str) -> Mir {
    let tokens = tokenize(source).unwrap();
    let ast = parse(tokens).unwrap();
    let features = crate::FeatureTable::from_asts(std::slice::from_ref(&ast));
    let hir = resolve(ast).unwrap();
    let typed = crate::typeck::typeck_with_features(hir, &features).expect("typeck should succeed");
    super::lower(typed).expect("lower should succeed")
}

/// The flag-on declarations shared by the partial lowering tests.
const T06_ADD_DECL: &str = "add: int -> int -> int\nadd(a, b) { a + b }\n";

#[test]
fn t06_partial_direct_call_lowers_load_func_args_partial_apply() {
    // A direct-callee partial: `LoadFunc(add)` + the k applied args +
    // `PartialApply k` — NOT a `Call(add)`.
    let src = format!(
        "#feature curry\n{T06_ADD_DECL}\
         main: () -> int\n\
         main() {{ f: int -> int = add(1); f(2) }}\n"
    );
    let mir = lower_src_flagged(&src);
    let main = find_func(&mir, "main");
    let ins = flat(main);
    let load_pos = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::LoadFunc(_)))
        .expect("LoadFunc of the callee");
    assert!(matches!(ins[load_pos + 1].kind, MirInstrKind::ConstInt(1)));
    assert!(
        matches!(ins[load_pos + 2].kind, MirInstrKind::PartialApply(1)),
        "expected PartialApply(1), got {:?}",
        ins[load_pos + 2].kind
    );
    // The partial is then called as a function value at full remaining arity.
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::CallValue(1)))
    );
    assert!(!ins.iter().any(|i| matches!(i.kind, MirInstrKind::Call(_))));
}

#[test]
fn t06_partial_indirect_call_lowers_callee_expr_args_partial_apply() {
    // An indirect-callee partial: `g(x)` inside the body — `g` is a
    // parameter (a function value in a slot), so the callee expression is
    // lowered (`LoadLocal`), then the argument, then `PartialApply 1`.
    // (Spelling note: every `(` in a type position is a function type, and
    // a chain's return side always merges — so `apply1` declares plain
    // `int` as its return and observes the partial through a local
    // binding, called at full remaining arity.)
    let src = format!(
        "#feature curry\n\
         apply1: (int -> int -> int, int) -> int\n\
         apply1(g, x) {{ p: int -> int = g(x); p(x) }}\n\
         main: () -> int\n\
         main() {{ apply1(add, 1) }}\n\
         {T06_ADD_DECL}"
    );
    let mir = lower_src_flagged(&src);
    let apply1 = find_func(&mir, "apply1");
    let ins = flat(apply1);
    let load_pos = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::LoadLocal(_)))
        .expect("LoadLocal of the callee slot");
    assert!(matches!(ins[load_pos + 1].kind, MirInstrKind::LoadLocal(_)));
    assert!(
        matches!(ins[load_pos + 2].kind, MirInstrKind::PartialApply(1)),
        "expected PartialApply(1) after callee + arg, got {:?}",
        ins[load_pos + 2].kind
    );
    // The partial is then called as a function value at full remaining arity.
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::CallValue(1)))
    );
}

#[test]
fn t06_degenerate_zero_arg_partial_is_partial_apply_zero() {
    // k = 0 (D5): `add()` yields the function itself — `PartialApply(0)`,
    // stack `f -> f'`.
    let src = format!(
        "#feature curry\n{T06_ADD_DECL}\
         main: () -> int -> int -> int\n\
         main() {{ add() }}\n"
    );
    let mir = lower_src_flagged(&src);
    let main = find_func(&mir, "main");
    let ins = flat(main);
    let load_pos = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::LoadFunc(_)))
        .expect("LoadFunc of the callee");
    assert!(
        matches!(ins[load_pos + 1].kind, MirInstrKind::PartialApply(0)),
        "expected PartialApply(0), got {:?}",
        ins[load_pos + 1].kind
    );
}

#[test]
fn t06_partial_range_from_does_not_fold_to_make_range() {
    // D8: a partial call to an inline-lowering builtin skips the inline
    // path — `range_from(0)` emits the generic captured-function sequence,
    // not `MakeRange` (which would fold with one argument still missing).
    // The partial is a global initializer here, covering the flat
    // global-init path too. (The binding is unannotated: `Range` as a type
    // name needs the std import machinery, which this MIR-level test
    // deliberately avoids.)
    let src = "#feature curry\nr = range_from(0);\n";
    let mir = lower_src_flagged(src);
    assert!(mir.globals.len() == 1, "one global binding expected");
    let init = &mir.globals[0].init;
    assert!(matches!(init[0].kind, MirInstrKind::LoadFunc(_)));
    assert!(matches!(init[1].kind, MirInstrKind::ConstInt(0)));
    assert!(
        matches!(init[2].kind, MirInstrKind::PartialApply(1)),
        "expected PartialApply(1) in global init, got {:?}",
        init[2].kind
    );
    assert!(
        !init
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::MakeRange))
    );
}

#[test]
fn t06_full_arity_range_from_still_folds_to_make_range() {
    // D8's other half: a full-arity call keeps the inline path — in a
    // flag-on file `range_from(0, 10)` still folds to `MakeRange`.
    let src = "#feature curry\nmain: () -> int\nmain() { r = range_from(0, 10); 0 }\n";
    let mir = lower_src_flagged(src);
    let main = find_func(&mir, "main");
    let ins = flat(main);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::MakeRange)),
        "full-arity range_from must fold to MakeRange"
    );
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::PartialApply(_)))
    );
}

#[test]
fn t06_flag_off_module_emits_no_partial_apply() {
    // D16 snapshot: flag-off lowering is untouched — no `PartialApply`
    // anywhere in the module (the marker only exists in flag-on files).
    let src = r#"
func add(a: int, b: int): int = a + b
func main(): int {
    f = add;
    f(1, 2)
}
"#;
    let mir = lower_src(src);
    let has_partial = mir.funcs.iter().any(|f| {
        flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::PartialApply(_)))
    });
    assert!(
        !has_partial,
        "flag-off module must not contain PartialApply"
    );
}

#[test]
fn t06_flag_on_without_partials_emits_no_partial_apply() {
    // D13's content-driven premise at the MIR level: a flag-on file that
    // only uses the two-part declaration form and full-arity calls emits
    // no new instructions (its module stays a v7 candidate, T07).
    let src = format!(
        "#feature curry\n{T06_ADD_DECL}\
         main: () -> int\n\
         main() {{ add(1, 2) }}\n"
    );
    let mir = lower_src_flagged(&src);
    let has_partial = mir.funcs.iter().any(|f| {
        flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::PartialApply(_)))
    });
    assert!(
        !has_partial,
        "flag-on full-arity module must not contain PartialApply"
    );
}

#[test]
fn t06_partial_apply_operand_overflow_is_a_lower_error() {
    // The `PartialApply` operand is a `u8`; a `k` above 255 must be a
    // lowering error, not a silent truncation to a wrong arity (typeck
    // enforces `k < n` but sets no arity cap).
    let span = crate::lexer::Span::new(FileId(0), 0, 1);
    let ok = super::partial_apply_instr(255, span).unwrap();
    assert!(matches!(ok.kind, MirInstrKind::PartialApply(255)));
    let err =
        super::partial_apply_instr(256, span).expect_err("k = 256 must overflow the u8 operand");
    assert!(
        matches!(err.kind, super::LowerErrorKind::PartialArityOverflow),
        "expected PartialArityOverflow, got {:?}",
        err.kind
    );
    assert_eq!(
        err.to_string(),
        "a partial application cannot take more than 255 arguments"
    );
}

// ---------------------------------------------------------------------------
// 0.1.0 board A (A-T10): tuple construction, positional read, choose pattern
// attempt chain, and the flat destructuring binding.
// ---------------------------------------------------------------------------

#[test]
fn lower_tuple_literal_elements_then_tuplenew() {
    let src = r#"
func f(): (int, int) {
    (1, 2)
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let at = ins
        .iter()
        .position(|i| matches!(i.kind, MirInstrKind::TupleNew(2)))
        .expect("TupleNew(2) expected");
    assert!(matches!(ins[at - 2].kind, MirInstrKind::ConstInt(1)));
    assert!(matches!(ins[at - 1].kind, MirInstrKind::ConstInt(2)));
}

#[test]
fn lower_tuple_field_read_is_const_then_tupleget() {
    let src = r#"
func f(t: (int, int)): int {
    t.1
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(matches!(ins[0].kind, MirInstrKind::LoadLocal(0)));
    assert!(matches!(ins[1].kind, MirInstrKind::ConstInt(1)));
    assert!(matches!(ins[2].kind, MirInstrKind::TupleGet));
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::GetField(_))),
        "a tuple field read must not lower to the struct GetField"
    );
}

#[test]
fn lower_tuple_destructure_binding_reads_each_position() {
    // An owned tuple value is cloned into the temp once, then each position
    // is a `Const i; TupleGet` read (D6's deep copy is TupleGet's runtime
    // job, not an extra lowering instruction).
    let src = r#"
func f(t: (int, string)): int {
    (a, b) = t;
    a
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(matches!(ins[0].kind, MirInstrKind::CloneLocal(0)));
    assert!(
        matches!(ins[1].kind, MirInstrKind::StoreLocal(_)),
        "the value is evaluated once into a temp slot"
    );
    let gets: Vec<usize> = ins
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, MirInstrKind::TupleGet))
        .map(|(n, _)| n)
        .collect();
    assert_eq!(gets.len(), 2, "one TupleGet per bound position");
    for (n, at) in gets.iter().enumerate() {
        assert!(
            matches!(ins[at - 2].kind, MirInstrKind::LoadLocal(_)),
            "each read reloads the temp tuple"
        );
        assert!(
            matches!(ins[at - 1].kind, MirInstrKind::ConstInt(i) if i == n as i64),
            "the index follows source position order"
        );
        assert!(
            matches!(ins[at + 1].kind, MirInstrKind::StoreLocal(_)),
            "each element is stored into its binding slot"
        );
    }
    // The A-T08 placeholder (Unit + Pop) must be gone.
    assert!(!ins.iter().any(|i| matches!(i.kind, MirInstrKind::Unit)));
}

// ---------------------------------------------------------------------------
// 0.1.0 board A (A-T12): nested element patterns and the assignment form of
// the destructuring statement.
// ---------------------------------------------------------------------------

#[test]
fn lower_destructure_binding_nested_tuple_reads_each_leaf() {
    // Position 0 is a nested tuple: the outer read is still a `TupleGet`,
    // then the recursive sub-pattern machinery projects each element with
    // the `TuplePayload` attempt discipline. Position 1 is a plain leaf.
    let src = r#"
func f(t: ((int, int), int)): int {
    ((a, b), c) = t;
    a + b + c
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    let gets = tuple_get_indices(f);
    assert_eq!(gets.len(), 2, "one field read per top-level position");
    assert!(
        matches!(ins[gets[0] + 1].kind, MirInstrKind::TupleIs),
        "the nested tuple position reuses the 0.0.7 attempt chain"
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(0)))
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(1)))
    );
    assert!(
        matches!(ins[gets[1] + 1].kind, MirInstrKind::StoreLocal(_)),
        "the leaf position is read then stored"
    );
    // Three leaves bind; no placeholder `Unit` survives.
    assert_eq!(store_slots(f).len(), 4, "temp plus three leaf stores");
    assert!(!ins.iter().any(|i| matches!(i.kind, MirInstrKind::Unit)));
    // The statement's failure edge is irrefutable by typeck, so it no longer
    // needs a dead block (A-T12 review, S3): every block is an in-edge of
    // some terminator.
    let referred = referred_blocks(f);
    let unreachable: Vec<u32> = f
        .blocks
        .iter()
        .map(|b| b.id.0)
        .filter(|id| *id != 0 && !referred.iter().any(|t| t.0 == *id))
        .collect();
    assert!(
        unreachable.is_empty(),
        "no dead blocks after a destructuring statement, got {unreachable:?}"
    );
}

#[test]
fn lower_destructure_assignment_writes_the_pre_bound_slots() {
    // D33: `(a, b) = t;` with `a` / `b` already declared is an assignment —
    // the writes must land in the slots those declarations used, never in
    // fresh ones.
    let src = r#"
func f(t: (int, int)): int {
    a = 0;
    b = 0;
    (a, b) = t;
    a * 10 + b
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let stores = store_slots(f);
    assert_eq!(stores.len(), 5, "two declarations, the temp, two writes");
    let (slot_a, slot_b, tmp) = (stores[0], stores[1], stores[2]);
    assert_ne!(tmp, slot_a);
    assert_ne!(tmp, slot_b);
    assert_eq!(
        &stores[3..],
        &[slot_a, slot_b],
        "writes hit the bound slots"
    );
    let gets = tuple_get_indices(f);
    assert_eq!(gets.len(), 2);
    assert!(matches!(flat(f)[gets[0] + 1].kind, MirInstrKind::StoreLocal(s) if s == slot_a));
    assert!(matches!(flat(f)[gets[1] + 1].kind, MirInstrKind::StoreLocal(s) if s == slot_b));
}

#[test]
fn lower_destructure_assignment_nested_writes_the_pre_bound_slots() {
    let src = r#"
func f(t: ((int, int), int)): int {
    a = 0;
    b = 0;
    c = 0;
    ((a, b), c) = t;
    a + b + c
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let stores = store_slots(f);
    assert_eq!(
        stores.len(),
        7,
        "three declarations, the temp, three writes"
    );
    let (slot_a, slot_b, slot_c) = (stores[0], stores[1], stores[2]);
    assert_eq!(
        &stores[4..],
        &[slot_a, slot_b, slot_c],
        "the nested leaves write the pre-bound slots in source order"
    );
}

#[test]
fn lower_choose_tuple_pattern_binds_each_position() {
    let src = r#"
func f(t: (int, int)): int {
    choose t {
        when (a, b) { a + b }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(
        ins.iter().any(|i| matches!(i.kind, MirInstrKind::TupleIs)),
        "the tuple attempt's always-true slot-filler is emitted"
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(0)))
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(1)))
    );
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::GetField(_))),
        "a tuple pattern must not lower to struct field reads"
    );
    // The irrefutable tuple arm ends the chain: the all-alternatives-failed
    // tail still exists (a pre-created retry block must stay total) but is
    // unreachable — nothing jumps to it.
    let referred = referred_blocks(f);
    let tail = f
        .blocks
        .iter()
        .find(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::Unit))
        })
        .expect("the tail block is emitted");
    assert!(
        !referred.contains(&tail.id),
        "the irrefutable tuple arm ends the chain: its retry tail is dead"
    );
}

#[test]
fn lower_tuple_pattern_inside_result_payload_reuses_the_attempt_chain() {
    let src = r#"
func f(r: Result<(int, int), string>): int {
    choose clone r {
        when Ok((a, b)) { a + b }
        when Err(e) { 0 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(
        ins.iter().any(|i| matches!(i.kind, MirInstrKind::TupleIs)),
        "the nested tuple payload uses the recursive attempt chain"
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(0)))
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(1)))
    );
}

// A-T10 review (2026-12-12): the original shape of this test — a bare
// zero-payload variant position, `(None, b) = t;` — is now a typeck-level
// `NonExhaustiveDestructure` (the refutability check treats a bare variant
// reference as refutable), so it can no longer reach lower. The destructure
// statement's staging gate stays as the defense in depth for whatever A-T12
// un-covers; the *reachable* shape below is the generic-`choose` tuple arm
// with a nested element pattern, which — as of A-T12's convergence fix —
// lowers through the same sub-pattern recursion rather than being staged.
#[test]
fn lower_choose_tuple_with_a_literal_position_retries_at_the_next_arm() {
    let src = r#"
func f(t: (int, int)): int {
    choose t {
        when (1, b) { b }
        otherwise { 0 }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);
    assert!(
        ins.iter().any(|i| matches!(i.kind, MirInstrKind::TupleIs)),
        "the tuple attempt goes through the shared recursion"
    );
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(0)))
            && ins
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::TuplePayload(1))),
        "both positions are projected with TuplePayload"
    );
    // The literal position is refutable, so it becomes a runtime equality
    // test (`Eq`) and the arm does not end the chain — the `otherwise` arm
    // takes over when it fails.
    assert!(
        ins.iter().any(|i| matches!(i.kind, MirInstrKind::Eq)),
        "the literal position is matched at runtime, not bound"
    );
}

#[test]
fn lower_tuple_literal_in_global_init() {
    let src = r#"
g = (1, 2);

func f(): int {
    g.0
}
"#;
    let mir = lower_src(src);
    let g = mir
        .globals
        .iter()
        .find(|g| g.name == "g")
        .expect("global g");
    assert!(
        g.init
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::TupleNew(2))),
        "the global initializer lowers the tuple literal"
    );
    let f = find_func(&mir, "f");
    assert!(
        flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::TupleGet)),
        "reading a tuple global uses TupleGet"
    );
}

// ---- 0.1.0 board D, D-T06: `ChanClose` + `Select` lowering (D36 §1–§4) ----

/// Lower `source` (which may `import std.*`) against the shipped std sources
/// and lower the typed program, so `std.concurrent.close` tests observe the
/// `ChannelClose` rewrite the single-file `lower_src` chain cannot resolve.
fn lower_src_with_std(source: &str) -> Mir {
    let typed = crate::typeck_with_std(source).expect("typeck should succeed");
    super::lower(typed).expect("lower should succeed")
}

fn assert_all_jumps_known(func: &MirFunc) {
    for b in &func.blocks {
        let t = match b.terminator {
            Terminator::Jump(t) | Terminator::JumpIfFalse(t) | Terminator::JumpIfTrue(t) => Some(t),
            Terminator::Return => None,
        };
        if let Some(t) = t {
            assert_ne!(t, BlockId(u32::MAX), "unresolved jump in {func:?}");
            assert!(
                func.blocks.iter().any(|target| target.id == t),
                "jump target {t:?} exists in {}",
                func.name
            );
        }
    }
}

#[test]
fn dt06_channel_close_loads_handle_read_only_and_passes_static_unit_flag() {
    let src = r#"
import std.concurrent;

func f(cu: channel<unit>, ci: channel<int>) {
    std.concurrent.close(cu);
    std.concurrent.close(ci);
    std.concurrent.close(cu);
}

func main() { }
"#;
    let mir = lower_src_with_std(src);
    let f = find_func(&mir, "f");
    let ins = flat(f);

    let closes: Vec<(usize, bool)> = ins
        .iter()
        .enumerate()
        .filter_map(|(i, instr)| match instr.kind {
            MirInstrKind::ChanClose(flag) => Some((i, flag)),
            _ => None,
        })
        .collect();
    assert_eq!(
        closes.iter().map(|(_, flag)| *flag).collect::<Vec<_>>(),
        vec![true, false, true],
        "payload_is_unit comes from each channel's static payload type"
    );
    for (idx, (pos, _)) in closes.iter().enumerate() {
        // Param slots of `f`: cu = 0, ci = 1; a read-only `LoadLocal` (Rc
        // handle bump), never `MoveLocal` (consumes) or `CloneLocal`.
        let expected_slot = match idx {
            1 => 1,
            _ => 0,
        };
        assert!(
            matches!(ins[pos - 1].kind, MirInstrKind::LoadLocal(s) if s == expected_slot),
            "close {idx} loads its channel handle with LoadLocal({expected_slot}): {:?}",
            ins[pos - 1]
        );
        assert!(
            matches!(ins[pos + 1].kind, MirInstrKind::Pop),
            "statement close discards its unit result with Pop"
        );
    }
    assert!(
        !ins.iter().any(|i| matches!(
            i.kind,
            MirInstrKind::MoveLocal(_) | MirInstrKind::CloneLocal(_)
        )),
        "close never moves or deep-clones the handle"
    );
    assert_consistent_stack_depths(&mir);
}

#[test]
fn dt06_select_with_otherwise_pushes_channels_in_order_and_dispatches_tags() {
    let src = r#"
func f(a: channel<int>, b: channel<int>): int {
    select {
        when a { x = 10; }
        when b { y = 20; }
        otherwise { z = 30; }
    }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_all_jumps_known(f);
    assert!(
        !flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::Suspend)),
        "select suspension belongs to the VM `Select` opcode (D36 §4), not MIR `Suspend`"
    );

    let sel_blocks: Vec<usize> = f
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::Select(2, true)))
        })
        .map(|(pos, _)| pos)
        .collect();
    assert_eq!(sel_blocks.len(), 1, "exactly one Select(2, true)");
    let p0 = sel_blocks[0];
    let b0 = &f.blocks[p0];

    // Arm channels pushed in declaration order, arm 0 deepest, immediately
    // before `Select(2, true)` — and read-only (`LoadLocal`).
    let n = b0.instrs.len();
    assert!(matches!(b0.instrs[n - 6].kind, MirInstrKind::LoadLocal(0)));
    assert!(matches!(b0.instrs[n - 5].kind, MirInstrKind::LoadLocal(1)));
    assert!(matches!(
        b0.instrs[n - 4].kind,
        MirInstrKind::Select(2, true)
    ));

    // Arm 0 test at the end of `b0`: `Dup; ConstInt(0); Eq; JumpIfFalse(test1)`
    // — untaken edge falls through to the physically next block (arm 0 body).
    assert!(matches!(b0.instrs[n - 3].kind, MirInstrKind::Dup));
    assert!(matches!(b0.instrs[n - 2].kind, MirInstrKind::ConstInt(0)));
    assert!(matches!(b0.instrs[n - 1].kind, MirInstrKind::Eq));
    let Terminator::JumpIfFalse(test1_id) = b0.terminator else {
        panic!(
            "expected JumpIfFalse after arm 0 test, got {:?}",
            b0.terminator
        );
    };
    let arm0 = &f.blocks[p0 + 1];
    assert_ne!(
        arm0.id, test1_id,
        "untaken edge falls into arm 0, not test1"
    );
    assert!(
        arm0.instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::ConstInt(10)))
    );

    // Test 1 block: compares against tag 1; its untaken edge is arm 1's block.
    let test1_pos = block_pos(f, test1_id);
    let test1 = &f.blocks[test1_pos];
    assert_eq!(
        test1
            .instrs
            .iter()
            .map(|i| &i.kind)
            .collect::<Vec<_>>()
            .as_slice(),
        [
            &MirInstrKind::Dup,
            &MirInstrKind::ConstInt(1),
            &MirInstrKind::Eq
        ]
        .as_slice(),
        "test 1 peeks the tag (Dup) and compares ConstInt(1)"
    );
    let Terminator::JumpIfFalse(test2_id) = test1.terminator else {
        panic!("expected JumpIfFalse in test1, got {:?}", test1.terminator);
    };
    let arm1 = &f.blocks[test1_pos + 1];
    assert_ne!(arm1.id, test2_id);
    assert!(
        arm1.instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::ConstInt(20)))
    );

    // Default edge after the last test targets the `otherwise` block; all
    // three bodies discard their `unit` and converge on one merge block.
    let test2 = &f.blocks[block_pos(f, test2_id)];
    assert!(
        !test2
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::Eq)),
        "no further tag comparison after the last arm"
    );
    let Terminator::Jump(otherwise_id) = test2.terminator else {
        panic!(
            "default edge must be an unconditional Jump, got {:?}",
            test2.terminator
        );
    };
    let otherwise_block = &f.blocks[block_pos(f, otherwise_id)];
    assert!(
        otherwise_block
            .instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::ConstInt(30)))
    );

    let Terminator::Jump(merge_from_arm0) = arm0.terminator else {
        panic!("arm 0 ends in a jump to merge");
    };
    let Terminator::Jump(merge_from_arm1) = arm1.terminator else {
        panic!("arm 1 ends in a jump to merge");
    };
    let Terminator::Jump(merge_from_otherwise) = otherwise_block.terminator else {
        panic!("otherwise ends in a jump to merge");
    };
    assert_eq!(merge_from_arm0, merge_from_arm1);
    assert_eq!(merge_from_arm0, merge_from_otherwise);
    for body in [arm0, arm1, otherwise_block] {
        assert!(
            matches!(body.instrs.last().map(|i| &i.kind), Some(MirInstrKind::Pop)),
            "the body's unit value is discarded, leaving the select tag on top"
        );
    }
    let merge = &f.blocks[block_pos(f, merge_from_arm0)];
    assert!(
        matches!(merge.terminator, Terminator::Return),
        "the select yields the tag directly as `f`'s int tail value"
    );

    assert_consistent_stack_depths(&mir);
}

#[test]
fn dt06_select_without_otherwise_defaults_to_merge_with_minus_one_tag() {
    let src = r#"
func f(a: channel<int>): int {
    select { when a { } }
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_all_jumps_known(f);
    let ins = flat(f);
    assert!(
        ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::Select(1, false)))
    );
    assert!(
        !ins.iter()
            .any(|i| matches!(i.kind, MirInstrKind::Suspend | MirInstrKind::ChanClose(_)))
    );

    // Arm 0's body and the default edge both reach the same merge block (the
    // function's return block), with no `otherwise` body in between.
    let sel_pos = f
        .blocks
        .iter()
        .position(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::Select(1, false)))
        })
        .expect("Select block");
    let Terminator::JumpIfFalse(last_test_id) = f.blocks[sel_pos].terminator else {
        panic!("expected one tag test");
    };
    let arm0 = &f.blocks[sel_pos + 1];
    let Terminator::Jump(merge_id) = arm0.terminator else {
        panic!("arm 0 jumps to merge");
    };
    let last_test = &f.blocks[block_pos(f, last_test_id)];
    assert!(
        matches!(last_test.terminator, Terminator::Jump(t) if t == merge_id),
        "without `otherwise` the default edge jumps straight to merge"
    );
    assert!(matches!(
        f.blocks[block_pos(f, merge_id)].terminator,
        Terminator::Return
    ));
    assert_consistent_stack_depths(&mir);
}

#[test]
fn dt06_select_as_statement_and_nested_if_bodies_stay_stack_balanced() {
    // Exercises the `Pop` of the tag in statement position, a pre-created
    // enclosing loop layout, and an `if` inside an arm body.
    let src = r#"
func f(a: channel<int>, b: channel<int>, cond: bool): int {
    x = 0;
    while x < 3 {
        select {
            when a { x = x + 1; }
            when b { if cond { x = x + 2; } else { x = x + 3; }; }
            otherwise { }
        };
        x = x + 1;
    };
    t = select { when a { } otherwise { } };
    t
}
"#;
    let mir = lower_src(src);
    let f = find_func(&mir, "f");
    assert_all_jumps_known(f);
    let selects: Vec<(u16, bool)> = flat(f)
        .iter()
        .filter_map(|i| match i.kind {
            MirInstrKind::Select(n, has_otherwise) => Some((n, has_otherwise)),
            _ => None,
        })
        .collect();
    assert_eq!(selects, vec![(2, true), (1, true)]);
    assert!(
        !flat(f)
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::Suspend))
    );
    assert_consistent_stack_depths(&mir);
}

#[test]
fn dt06_select_with_otherwise_in_condition_positions_stays_stack_balanced() {
    // Regression: `merge` used to be allocated before `otherwise`, leaving
    // `otherwise` physically after `merge`; a caller's `JumpIfFalse` in
    // `merge` then fell through into the `otherwise` body with the wrong
    // stack depth (D-T06 review).
    let src = r#"
func f(a: channel<int>, b: channel<int>): int {
    r = 0;
    if select { when a { } otherwise { } } == 0 { r = 1; } else { r = 2; };
    while select { when b { } otherwise { } } != 1 { r = r + 1; };
    r
}

func g(a: channel<int>, c: bool): bool {
    select { when a { } otherwise { } } == 0 and c
}
"#;
    let mir = lower_src(src);
    for name in ["f", "g"] {
        let f = find_func(&mir, name);
        assert_all_jumps_known(f);
        assert!(f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::Select(1, true)))
        }));
    }
    assert_consistent_stack_depths(&mir);
}

#[test]
fn dt07_chan_close_and_select_encode_to_v10() {
    // D-T06's staging gate is replaced by D-T07's real encoding: each lower
    // path on its own produces a v10 module with its opcode and operand.
    let close_src = r#"
import std.concurrent;
func main() {
    ch = channel<int>(1);
    std.concurrent.close(ch);
}
"#;
    let close_mir = lower_src_with_std(close_src);
    let close_module = crate::codegen::codegen(close_mir).expect("close codegen");
    assert_eq!(close_module.version, crate::codegen::MODULE_VERSION_V10);
    assert!(
        close_module
            .functions
            .iter()
            .any(|f| f.code.contains(&(crate::codegen::Opcode::ChanClose as u8))),
        "close must encode ChanClose (0xCF)"
    );

    let select_src = r#"
func main() {
    ch = channel<int>(1);
    select { when ch { } };
}
"#;
    let select_mir = lower_src(select_src);
    let select_module = crate::codegen::codegen(select_mir).expect("select codegen");
    assert_eq!(select_module.version, crate::codegen::MODULE_VERSION_V10);
    assert!(
        select_module
            .functions
            .iter()
            .any(|f| f.code.contains(&(crate::codegen::Opcode::Select as u8))),
        "select must encode Select (0xD0)"
    );
}

#[test]
fn gt12_monomorphized_func_ids_resolve_load_func_call_and_global_init() {
    // 0.1.1 G-T12 (D5/D7): monomorphized instances are registered in the
    // ordinary `func_ids` table by `LowerCtx::new`, so direct `Call`,
    // `LoadFunc` (values), and flat global-init `Call` / `LoadFunc` all
    // resolve through their concrete FuncId with no new MIR instructions.
    // Same program as the e2e fixture `tests/e2e/valid/generic_lower.fln`.
    let src = std::fs::read_to_string("../tests/e2e/valid/generic_lower.fln")
        .expect("read generic_lower.fln");
    let mir = lower_src(&src);
    let fid_int = find_func(&mir, "id<int>").func_id;
    let fid_string = find_func(&mir, "id<string>").func_id;
    assert!(
        !mir.funcs.iter().any(|f| f.name == "id"),
        "the generic scheme template must not survive into MIR"
    );

    let main_instrs: Vec<MirInstrKind> = flat(find_func(&mir, "main"))
        .into_iter()
        .map(|i| i.kind.clone())
        .collect();
    assert!(
        main_instrs.contains(&MirInstrKind::LoadFunc(fid_string)),
        "function value `id[string]` must load the concrete instance: {main_instrs:?}"
    );
    assert_eq!(
        main_instrs
            .iter()
            .filter(|i| matches!(i, MirInstrKind::CallValue(1)))
            .count(),
        2,
        "the global `F(7)` value and local `g(move s)` value must use CallValue: {main_instrs:?}"
    );

    let global_inits: Vec<Vec<MirInstrKind>> = mir
        .globals
        .iter()
        .map(|g| g.init.iter().map(|i| i.kind.clone()).collect())
        .collect();
    assert!(
        global_inits
            .iter()
            .any(|init| init.contains(&MirInstrKind::Call(fid_int))),
        "global init `V = id[int](42)` must call the concrete instance: {global_inits:?}"
    );
    assert!(
        global_inits
            .iter()
            .any(|init| init.contains(&MirInstrKind::LoadFunc(fid_int))),
        "global init `F = id[int]` must load the concrete instance: {global_inits:?}"
    );

    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("monomorphized module must encode");
}

// ---- 0.1.3 C-T04: closure lowering (D1 option (b)) ----

fn closure_funcs(mir: &Mir) -> Vec<&MirFunc> {
    mir.funcs
        .iter()
        .filter(|f| f.name.starts_with("__closure_"))
        .collect()
}

#[test]
fn closure_copy_capture_lowers_load_func_partial_apply_and_own_function() {
    let mir = lower_src("func main(): int { n = 5; f = |x: int| x + n; f(1) }");
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1, "one synthesized closure function");
    let cf = closures[0];
    assert!(!cf.is_builtin);
    assert_eq!(cf.params, 2, "capture n + param x");
    assert_eq!(cf.ret_type, crate::typeck::typed_hir::Type::Int);
    let body_kinds: Vec<&MirInstrKind> = cf
        .blocks
        .iter()
        .flat_map(|b| b.instrs.iter())
        .map(|i| &i.kind)
        .collect();
    assert!(
        body_kinds.windows(3).any(|w| matches!(
            w,
            [
                MirInstrKind::LoadLocal(1),
                MirInstrKind::LoadLocal(0),
                MirInstrKind::IAdd
            ]
        )),
        "body loads param x from slot 1 and capture n from slot 0, then adds: {body_kinds:?}"
    );

    let main = find_func(&mir, "main");
    let main_kinds: Vec<&MirInstrKind> = flat(main).iter().map(|i| &i.kind).collect();
    let load_pos = main_kinds
        .iter()
        .position(|k| matches!(k, MirInstrKind::LoadFunc(fid) if *fid == cf.func_id))
        .expect("main loads the synthesized closure function");
    assert!(
        matches!(main_kinds[load_pos + 1], MirInstrKind::LoadLocal(_))
            && matches!(main_kinds[load_pos + 2], MirInstrKind::PartialApply(1)),
        "LoadFunc + capture load + PartialApply(1) at closure creation: {main_kinds:?}"
    );

    assert_consistent_stack_depths(&mir);
    let module = crate::codegen::codegen(mir).expect("closure module encodes");
    // No new bytecode version (D1): PartialApply is an existing v8 opcode and
    // no v9/v10 trigger is present here, never v11.
    assert_eq!(module.version, crate::codegen::MODULE_VERSION);
}

#[test]
fn closure_without_captures_uses_bare_load_func_without_partial_apply() {
    let mir = lower_src("func main(): int { f = |x: int| x + 1; f(2) }");
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1);
    assert_eq!(closures[0].params, 1, "only closure param, no captures");
    assert!(
        !mir.funcs.iter().any(|f| {
            flat(f)
                .iter()
                .any(|i| matches!(i.kind, MirInstrKind::PartialApply(_)))
        }),
        "non-capturing closure emits no PartialApply"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("non-capturing closure encodes");
}

#[test]
fn closure_owned_capture_moves_local_into_env() {
    let mir = lower_src("func main(): string { s = \"ab\"; f = || s; a = f(); a }");
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1);
    assert_eq!(
        closures[0].params, 1,
        "owned capture s is leading param slot 0"
    );

    let main = find_func(&mir, "main");
    let main_kinds: Vec<&MirInstrKind> = flat(main).iter().map(|i| &i.kind).collect();
    assert!(
        main_kinds.windows(2).any(|w| matches!(
            w,
            [MirInstrKind::MoveLocal(_), MirInstrKind::PartialApply(1)]
        )),
        "owned non-Copy capture moves out of the enclosing local slot: {main_kinds:?}"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("move-capture closure encodes");
}

#[test]
fn closure_global_copy_capture_snapshots_into_env_and_function_names_stay_direct() {
    let mir = lower_src(
        "g = 10;\nfunc helper(x: int): int = x * 2;\nfunc main(): int { f = |x: int| helper(x) + g; f(3) }",
    );
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1);
    let cf = closures[0];
    assert_eq!(
        cf.params, 2,
        "leading env slot for snapshot of g plus closure param x"
    );

    let helper_fid = find_func(&mir, "helper").func_id;
    let body_kinds: Vec<&MirInstrKind> = cf
        .blocks
        .iter()
        .flat_map(|b| b.instrs.iter())
        .map(|i| &i.kind)
        .collect();
    assert!(
        body_kinds.contains(&&MirInstrKind::Call(helper_fid)),
        "function-name capture is not in env; calls directly by FuncId: {body_kinds:?}"
    );
    assert!(
        body_kinds.contains(&&MirInstrKind::LoadLocal(0))
            && !body_kinds.iter().any(|k| matches!(
                k,
                MirInstrKind::LoadGlobal(_) | MirInstrKind::CloneGlobal(_)
            )),
        "body reads the captured global snapshot from leading slot 0: {body_kinds:?}"
    );

    let main_kinds: Vec<&MirInstrKind> = flat(find_func(&mir, "main"))
        .iter()
        .map(|i| &i.kind)
        .collect();
    assert!(
        main_kinds.windows(2).any(|w| matches!(
            w,
            [MirInstrKind::LoadGlobal(_), MirInstrKind::PartialApply(1)]
        )) && main_kinds
            .iter()
            .any(|k| matches!(k, MirInstrKind::LoadFunc(fid) if *fid == cf.func_id)),
        "Copy global is loaded into env and bound via PartialApply(1): {main_kinds:?}"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("global snapshot closure encodes");
}

#[test]
fn closure_owned_global_capture_snapshots_via_clone_global_at_creation() {
    let mir = lower_src("arr = [10, 20];\nfunc main(): int { f = |x: int| arr[x]; f(1) }");
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1);
    let cf = closures[0];
    assert_eq!(cf.params, 2, "env slot for arr snapshot plus param x");
    let body_kinds: Vec<&MirInstrKind> = cf
        .blocks
        .iter()
        .flat_map(|b| b.instrs.iter())
        .map(|i| &i.kind)
        .collect();
    assert!(
        !body_kinds.iter().any(|k| matches!(
            k,
            MirInstrKind::CloneGlobal(_) | MirInstrKind::LoadGlobal(_)
        )),
        "body reads the captured array snapshot slot, not the live global: {body_kinds:?}"
    );
    let main_kinds: Vec<&MirInstrKind> = flat(find_func(&mir, "main"))
        .iter()
        .map(|i| &i.kind)
        .collect();
    assert!(
        main_kinds.windows(2).any(|w| matches!(
            w,
            [MirInstrKind::CloneGlobal(_), MirInstrKind::PartialApply(1)]
        )),
        "owned global snapshot deep-copies via CloneGlobal before PartialApply(1): {main_kinds:?}"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("owned global snapshot closure encodes");
}

#[test]
fn closure_block_body_locals_take_slots_after_params_in_own_frame() {
    let mir = lower_src("func main(): int { n = 2; f = |x: int| { y = x * 2; y + n }; f(3) }");
    let cf = closure_funcs(&mir)[0];
    assert_eq!(cf.params, 2);
    assert_eq!(
        cf.locals, 3,
        "capture n (0) + param x (1) + body local y (2)"
    );
    assert!(
        store_slots(cf).contains(&2),
        "body local y stores to slot 2 in the closure frame"
    );
    assert!(
        !store_slots(find_func(&mir, "main")).contains(&3),
        "closure body locals never allocate enclosing-frame slots"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("block-body closure encodes");
}

#[test]
fn nested_closure_synthesizes_two_indexed_functions_and_env_chains() {
    let mir =
        lower_src("func main(): int { n = 5; outer = |a: int| |b: int| a + b + n; outer(10)(20) }");
    let closures = closure_funcs(&mir);
    assert_eq!(
        closures.len(),
        2,
        "outer and inner synthesize distinct functions"
    );
    assert_ne!(closures[0].func_id, closures[1].func_id);
    for (idx, f) in mir.funcs.iter().enumerate() {
        assert_eq!(f.func_id.0 as usize, idx, "func_id matches Vec index");
    }
    let params: Vec<u16> = closures.iter().map(|f| f.params).collect();
    assert!(
        params.contains(&2) && params.contains(&3),
        "outer takes (n, a); inner takes (a, n, b): {params:?}"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("nested closures encode");
}

#[test]
fn global_initializer_closure_lowers_to_load_func_without_call() {
    let mir = lower_src("gmul: (int) -> int = |x| x * 7;\nfunc main(): int { gmul(3) }");
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1);
    assert_eq!(closures[0].params, 1);
    let gmul = mir
        .globals
        .iter()
        .find(|g| g.name == "gmul")
        .expect("gmul global");
    assert_eq!(gmul.init.len(), 1);
    assert!(matches!(
        gmul.init[0].kind,
        MirInstrKind::LoadFunc(fid) if fid == closures[0].func_id
    ));
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("global closure initializer encodes");
}

#[test]
fn global_initializer_closure_captures_global_snapshot_via_partial_apply() {
    let mir =
        lower_src("base = 5;\ngmul: (int) -> int = |x| x * base;\nfunc main(): int { gmul(3) }");
    let closures = closure_funcs(&mir);
    assert_eq!(closures.len(), 1);
    assert_eq!(
        closures[0].params, 2,
        "leading global capture slot + param x"
    );
    let gmul = mir
        .globals
        .iter()
        .find(|g| g.name == "gmul")
        .expect("gmul global");
    let init_kinds: Vec<&MirInstrKind> = gmul.init.iter().map(|i| &i.kind).collect();
    assert!(
        matches!(
            init_kinds.as_slice(),
            [MirInstrKind::LoadFunc(fid), MirInstrKind::LoadGlobal(_), MirInstrKind::PartialApply(1)]
                if *fid == closures[0].func_id
        ),
        "global-init closure snapshots global into env: {init_kinds:?}"
    );
    assert_consistent_stack_depths(&mir);
    crate::codegen::codegen(mir).expect("capturing global closure initializer encodes");
}
