//! Core interpreter loop.

use fleen_compiler::codegen::{Const, FuncId, MODULE_VERSION_V10, Module, Opcode};

use crate::error::{RuntimeError, RuntimeErrorKind};
use crate::executor::{Scheduler, Task};
use crate::fmt::fmt_scalar;
use crate::frame::{CallFrame, FutureFrame, FutureState};
use crate::value::{ChannelInner, MapCell, MapKey, Value};
use std::cell::RefCell;
use std::rc::Rc;

pub(crate) const MAX_CALL_DEPTH: usize = 1024;

/// The process-wide monotonic-clock epoch: one `OnceLock` start instant
/// shared by the VM (`Vm::now_mono_ms`) and the scheduler
/// (`Scheduler::now_ms`), so sleep deadlines are computed and compared on
/// a single timebase.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn mono_ms() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as i64
}

/// Wasm stub: no monotonic clock in wasm32-unknown-unknown. Timers are
/// stubbed to return immediately (T16, D8), so a constant epoch is safe.
#[cfg(target_arch = "wasm32")]
pub(crate) fn mono_ms() -> i64 {
    0
}

/// What a deep copy of a value would fork or alias (0.0.4 review fix): a
/// `Future` anywhere inside the value duplicates the suspended frame, a
/// `Channel` aliases the shared buffer. The walk mirrors typeck's
/// container-aware rules (`Type::contains_future` / `contains_channel` see
/// through `Result` payloads and array elements), so backstops that copy a
/// whole value use it instead of matching only the top variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeepFork {
    Future,
    Channel,
    /// A `ptr` whose cell would be aliased (Rc-bumped) by a copy. Mirrors
    /// `Channel`: a **top-level** ptr handle load is legal (it is the
    /// `LoadPtr`/`StorePtr` source — typeck seals `clone p` with
    /// `CloneOfPointer`), so callers guard the bare form; a ptr *buried* in a
    /// container is the silent alias, and typeck rejects it too (non-Copy).
    Ptr,
}

fn deep_fork_kind(v: &Value) -> Option<DeepFork> {
    match v {
        Value::Future(_) => Some(DeepFork::Future),
        Value::Channel(_) => Some(DeepFork::Channel),
        Value::Ptr(_) => Some(DeepFork::Ptr),
        Value::Ok(inner) | Value::Err(inner) => deep_fork_kind(inner),
        Value::Arr(elems) => elems.iter().find_map(deep_fork_kind),
        // 0.0.6 T07: an enum value is a container — its payloads travel with
        // the same copy rules as `Ok`/`Err` fields (D1: payloads obey
        // struct-field storage rules, and typeck rejects Future/channel/ptr
        // payloads anyway; this is the forged-bytecode backstop).
        Value::Enum { payload, .. } => payload.iter().find_map(deep_fork_kind),
        // 0.0.8 T08: a captured function value is a container too — the
        // capture list travels with the value on every copy (D11), so a
        // Future/channel/ptr *capture* would alias exactly like one buried
        // in an array. Typeck rejects ref/ptr partials (D9) but currently
        // admits Future/channel captures, so this backstop must see inside
        // the list.
        Value::Func { captures, .. } => captures.iter().find_map(deep_fork_kind),
        // 0.0.11 T05: a map is a container — its values travel with the
        // same copy rules as array/enum payloads (D8: insertion order, deep
        // copy on clone).
        Value::Map(cell) => cell.data.values().find_map(deep_fork_kind),
        // 0.1.0 A-T11: a tuple is a container like an array — its elements
        // travel with the same copy rules. Typeck rejects Future/channel
        // payloads in the element positions today (the element-storable
        // discipline), so this is the forged-bytecode backstop (the same
        // shape as the Enum arm).
        Value::Tuple(elems) => elems.iter().find_map(deep_fork_kind),
        _ => None,
    }
}

/// Refuse a copy of a value whose fork-kind payload is *buried* in a
/// container (array/enum/`Ok`/`Err`/capture list). The shared form of the
/// copy-path backstops: a top-level `Value::Channel` stays legal (the clone
/// is the intended `Rc` bump — handle semantics), while a Future/Ptr at the
/// top level can only reach a copy through forged bytecode. Sites that have
/// no top-level exemption (GetField, EnumPayload, PartialApply — the value
/// there is always *inside* something) should use
/// [`reject_deep_fork_unconditional`] instead.
fn reject_deep_fork(v: &Value) -> Result<(), RuntimeErrorKind> {
    match deep_fork_kind(v) {
        Some(DeepFork::Future) => Err(RuntimeErrorKind::FutureNotClonable),
        Some(DeepFork::Channel) if !matches!(v, Value::Channel(_)) => {
            Err(RuntimeErrorKind::ChannelNotClonable)
        }
        Some(DeepFork::Ptr) if !matches!(v, Value::Ptr(_)) => Err(RuntimeErrorKind::PtrNotClonable),
        _ => Ok(()),
    }
}

/// Unconditional form for sites where the value being copied is by
/// construction *nested* (a field read, a payload read, a capture being
/// 0.0.11 (review): the shared prologue of the `std.map.*` intrinsics —
/// resolve the first argument through a borrow handle (`ref map[K, V]` read
/// path) and take its `MapCell`; anything else on the slot is malformed
/// bytecode. One macro instead of eight copies of the same three lines (a
/// `macro_rules!` cannot live inside an `impl`, so this sits at module
/// scope next to the other VM helpers).
macro_rules! map_cell_arg {
    // Statement form: it binds the `Resolved` to `$binding` so the borrow
    // inside `$cell` outlives the statement (an expression form would drop
    // the temporary — E0716).
    ($self:ident, $args:expr, $binding:ident, $cell:ident) => {
        let $binding = $self.read_ref(&$args[0])?;
        let $cell = match $binding.as_value() {
            Value::Map(cell) => cell,
            _ => return Err(RuntimeErrorKind::StackShape),
        };
    };
}

/// Iterate a map's `(key, value)` pairs in insertion order — shared by
/// `std.map.values` and `std.map.entries`.
fn map_ordered_entries(cell: &MapCell) -> impl Iterator<Item = (&Value, &Value)> {
    cell.order.iter().filter_map(|k| {
        let map_key = MapKey(k.clone());
        cell.data.get(&map_key).map(|v| (k, v))
    })
}

/// merged): a fork kind at any depth is refused outright.
fn reject_deep_fork_unconditional(v: &Value) -> Result<(), RuntimeErrorKind> {
    match deep_fork_kind(v) {
        Some(DeepFork::Future) => Err(RuntimeErrorKind::FutureNotClonable),
        Some(DeepFork::Channel) => Err(RuntimeErrorKind::ChannelNotClonable),
        Some(DeepFork::Ptr) => Err(RuntimeErrorKind::PtrNotClonable),
        None => Ok(()),
    }
}

/// Build an `Err` value carrying a message string — the failure shape of
/// the `std.str` intrinsics (0.0.9 D3, 0.1.0 D24).
fn err_value(msg: String) -> Value {
    Value::Err(Box::new(Value::Str(msg.into())))
}

/// The virtual machine.
///
/// Executes the bytecode produced by `fleen-compiler::codegen`. Builtin
/// functions run host-side. A global whose descriptor has `mutable ==
/// false` may only be written while the currently executing function is
/// named `__init__` (the module initializer); writes elsewhere raise
/// [`RuntimeErrorKind::ImmutableGlobal`].
pub struct Vm {
    module: Module,
    /// Shared operand stack.  `pub(crate)` so the coroutine snapshot/restore
    /// helpers (T04) and their tests can move frame regions in and out of it.
    pub(crate) stack: Vec<Value>,
    /// Live call frames, innermost last.
    pub(crate) frames: Vec<CallFrame>,
    globals: Vec<Value>,
    /// The host program's command-line arguments (0.0.3 V06), served to
    /// Fleen by `std.os.args` — without `argv[0]`.
    program_args: Vec<String>,
    /// Suppress `print` / `std.io.println` output (0.0.5 --quiet).
    quiet: bool,
    /// When set, `print` / `std.io.println` append to this buffer instead of
    /// writing to process stdout. Used by the wasm playground (T16) to capture
    /// program output without changing VM semantics.
    output_buf: Option<String>,
    /// Cooperative task scheduler (0.0.4 T06). Non-empty while `std.async.run`
    /// has spawned tasks that have not all completed; `run_inner` drives it
    /// to empty before returning.
    scheduler: Scheduler,
    /// The task chain most recently detached by a `Suspend` (0.0.4 T06). Set by
    /// the `Suspend` dispatch, consumed by `run_inner`, which parks it in the
    /// scheduler. One slot — only the innermost instruction can suspend, so a
    /// step yields exactly one task.
    pending: Option<Task>,
    /// Set when a drive must join the scheduler before the (synchronous) caller
    /// frame may continue: `std.async.run` spawning tasks, or a top-level bare
    /// `await` whose root suspended. `run_inner` drains the scheduler to empty
    /// (the join) and only then steps the caller frame.
    need_join: bool,
    /// Deadline (monotonic ms) set by `std.io.sleep` for the *exact* suspension
    /// point (function + instruction pointer after `Suspend`).  A `sleep` call
    /// inside a synchronous helper must not leak its deadline into a later
    /// unrelated `Suspend` (e.g. from `yield_now`).  Stored as
    /// `(func_id, suspend_ip, deadline_ms)` and only consumed when the
    /// `Suspend` dispatch is at that identical location.
    sleep_deadline: Option<(usize, usize, i64)>,
    /// When `std.async.run` is called from inside an async body, the ids of
    /// the tasks it spawned.  The following `Suspend` will park the caller;
    /// instead of re-enqueueing it immediately, `run_inner`/`drive_join`
    /// create a `JoinWait` and drive the scheduler until every spawned task
    /// has completed.  (An empty vec — `run([])` — means nothing to wait
    /// for: the parked caller is re-enqueued immediately.)
    nested_run_expected: Option<Vec<u64>>,
    /// Stack of suspended tasks each waiting for a nested `std.async.run` to
    /// complete all its spawned tasks (outermost first).  A stack, because a
    /// resumed waiter's own continuation may call `std.async.run` again
    /// before the outer join has released it; overwriting a single slot
    /// would drop the outer waiter's parked chain.
    waiting_join: Vec<JoinWait>,
    /// Set when the running task parked on a channel (0.0.4 T07): its chain
    /// moved into the channel's sender/receiver queue, so unlike `Suspend`
    /// there is no `pending` task to re-enqueue — the waker owns it now.
    /// Consumed by `run_inner`/`drive_join` to keep driving the remaining
    /// tasks instead of treating the park as a completion.
    suspended_on_channel: bool,
    /// One handle per channel that currently has parked tasks (T07). The
    /// parked chain lives *inside* `ChannelInner`, and a parked task's frame
    /// no longer holds the channel handle (`send`/`recv` popped it before
    /// suspending) — without this registry the last live handle dropping
    /// would deallocate the `ChannelInner` and silently lose the parked
    /// task. It also roots the T07b deadlock scan. Deduplicated by inner
    /// pointer, so it is bounded by the number of distinct channels.
    channel_waiters: Vec<Value>,
    /// Tasks parked inside a no-`otherwise` `Select` with no recv-ready arm
    /// (0.1.0 D-T08, D36 §4). Unlike single-channel `senders`/`receivers`
    /// queues, one entry spans `n` channels: it holds the `Rc` handles (rooting
    /// those `ChannelInner`s while the task's chain is detached) and the
    /// suspended chain, which resumes *at* its `Select` instruction to re-poll.
    /// Entries are removed when woken (or on abort), so the list contains only
    /// currently parked select tasks.
    select_waiters: Vec<SelectWaiter>,
    /// Counter for `std.async.run`'s task ids (0.0.4 T06). Ids are unique per
    /// VM instance and never reused, so a completed task's id can never be
    /// mistaken for a later spawn.
    next_task_id: u64,
}

/// A suspended task waiting for a nested `std.async.run` to complete all its
/// spawned tasks before resuming.
#[derive(Debug)]
struct JoinWait {
    /// The suspended caller task.
    task: Task,
    /// Ids of the spawned tasks that have **not** completed yet.  A completion
    /// counts against the waiter whose `pending` set contains the finished
    /// task's root-frame id — never against a sibling completing at the same
    /// boundary.  Empty means the join is already satisfied.
    pending: Vec<u64>,
}

/// A task suspended on a no-`otherwise` `Select` (0.1.0 D-T08, D36 §4).
#[derive(Debug)]
struct SelectWaiter {
    /// The arm channel handles in declaration order (kept so wake checks can
    /// poll recv-readiness without touching the suspended frame's stack).
    channels: Vec<Rc<RefCell<ChannelInner>>>,
    /// Suspended frame chain, resuming at the `Select` instruction's own `ip`
    /// with the `n` channel handles still on its innermost operands.
    chain: Vec<FutureFrame>,
}

/// Whether a `recv` on this channel could complete right now (D36 §4): buffer
/// non-empty, a parked sender to take from, or closed (residual drain or EOF).
fn channel_is_recv_ready(ch: &ChannelInner) -> bool {
    ch.closed || !ch.buffer.is_empty() || !ch.senders.is_empty()
}

impl Vm {
    /// Create a VM ready to execute `module`.
    ///
    /// All globals are initialized to [`Value::Unit`]; the module's
    /// `__init__` function is expected to overwrite them.
    pub fn new(module: Module) -> Self {
        Self::with_args(module, Vec::new())
    }

    /// Create a VM with the program's command-line arguments (0.0.3 V06),
    /// exposed to Fleen through `std.os.args` (without `argv[0]`).
    pub fn with_args(module: Module, program_args: Vec<String>) -> Self {
        let n_globals = module.globals.len();
        Vm {
            module,
            stack: Vec::new(),
            frames: Vec::new(),
            globals: vec![Value::Unit; n_globals],
            program_args,
            quiet: false,
            output_buf: None,
            scheduler: Scheduler::new(),
            pending: None,
            need_join: false,
            sleep_deadline: None,
            nested_run_expected: None,
            waiting_join: Vec::new(),
            suspended_on_channel: false,
            channel_waiters: Vec::new(),
            select_waiters: Vec::new(),
            next_task_id: 0,
        }
    }

    /// Set whether `print` / `std.io.println` output is suppressed.
    pub fn with_quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    /// Capture `print` / `std.io.println` output into an internal buffer
    /// instead of writing to process stdout. Use [`Self::take_output`] to
    /// retrieve it. Intended for the wasm playground (T16); native behavior
    /// is unchanged when not enabled.
    pub fn with_capture_output(mut self) -> Self {
        self.output_buf = Some(String::new());
        self
    }

    /// Return captured stdout and clear the buffer. Returns an empty string
    /// when output capture is not enabled.
    pub fn take_output(&mut self) -> String {
        self.output_buf.take().unwrap_or_default()
    }

    /// Borrow the captured stdout buffer (empty when capture is not enabled).
    pub fn captured_output(&self) -> &str {
        self.output_buf.as_deref().unwrap_or("")
    }

    /// Emit one output line. When output capture is enabled (T16 wasm
    /// playground), the line is appended to the buffer; otherwise it is
    /// written to process stdout unless [`Vm::with_quiet`] is set.
    fn emit_line(&mut self, line: &str) {
        if let Some(buf) = &mut self.output_buf {
            buf.push_str(line);
            buf.push('\n');
        } else if !self.quiet {
            #[cfg(not(target_arch = "wasm32"))]
            println!("{line}");
            #[cfg(target_arch = "wasm32")]
            let _ = line;
        }
    }

    /// Monotonic clock in milliseconds for deadline calculations.
    /// Uses a process-wide start instant so all clock readers (the VM and
    /// the scheduler) share the same timebase — deadlines are computed and
    /// compared against one epoch, never two.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn now_mono_ms(&self) -> i64 {
        mono_ms()
    }

    /// Run the module's `entry` function to completion.
    ///
    /// Accepts bytecode versions 1 (0.0.1) through 5 (0.0.5). On
    /// failure the [`RuntimeError`] carries the source location of the
    /// failing instruction when one can be determined (0.0.2 U10).
    pub fn run(&mut self) -> Result<Value, RuntimeError> {
        match self.run_inner() {
            Ok(value) => Ok(value),
            Err(kind) => {
                // The run is aborting: drain every channel's parked chains and
                // buffered payloads. The parked frames hold their channel's
                // handle (the `move ch` parameter), so the chain ↔ `ChannelInner`
                // queues edges form an `Rc` cycle that would otherwise keep the
                // aborted tasks' stacks alive until process exit (0.0.4 review
                // fix). Aborting drops the coroutines — the documented `Drop`
                // release path for a future that is never resumed (D1).
                self.release_channel_waiters();
                Err(self.locate_error(kind))
            }
        }
    }

    /// Drain every rooted channel's sender/receiver queues and buffer
    /// (abort path — see [`Self::run`]).
    fn release_channel_waiters(&mut self) {
        for waiter in &self.channel_waiters {
            if let Value::Channel(inner) = waiter {
                let mut ch = inner.borrow_mut();
                ch.senders.clear();
                ch.receivers.clear();
                ch.buffer.clear();
            }
        }
        self.select_waiters.clear();
    }

    fn run_inner(&mut self) -> Result<Value, RuntimeErrorKind> {
        // 0.0.7 T07/D8: v7 adds only the descriptive `type_param_count` field
        // per `enum_defs` entry — the opcode set and `Value::Enum` shape are
        // identical to v6, so the run gate extends rather than changes.
        // 0.0.8 T07/D13/D15: v8 is accepted unconditionally (the VM is
        // flag-blind). Structurally v8 differs from v7 by the `PartialApply`
        // opcode only; executing it lands with T08 (function-value captures)
        // and is rejected below until then.
        if !(1..=MODULE_VERSION_V10).contains(&self.module.version) {
            return Err(RuntimeErrorKind::UnsupportedVersion(self.module.version));
        }
        let entry = self.module.entry;
        self.call(entry, 0)?;
        loop {
            // A `Suspend` parks the current task in `self.pending`; park it and
            // remember the caller frame must not continue until the scheduler
            // (its join) drains. The deadline (if any) was already attached to
            // the task by the `Suspend` dispatch, keyed to the exact suspend point.
            if let Some(task) = self.pending.take() {
                match self.nested_run_expected.take() {
                    // Nested `std.async.run` from an async body: the suspended
                    // caller must wait for every spawned task to complete.
                    Some(ids) if !ids.is_empty() => {
                        self.waiting_join.push(JoinWait { task, pending: ids });
                    }
                    // Synchronous caller path, or `run([])` — nothing to wait
                    // for; the parked task re-enters the scheduler directly.
                    _ => self.scheduler.enqueue(task),
                }
                self.need_join = true;
            }
            // A channel park (0.0.4 T07) detached the task's chain into the
            // channel's sender/receiver queue — the waker owns it now — so
            // there is no `pending` task; only the join signal remains.
            if self.suspended_on_channel {
                self.suspended_on_channel = false;
                self.need_join = true;
            }
            // A re-drive boundary (a top-level `await` whose root suspended, or
            // a `std.async.run` build that spawned tasks): the synchronous
            // caller frame is parked at its join, so run every task in the
            // scheduler to completion before stepping it again.
            if self.need_join {
                self.need_join = false;
                self.drive_join()?;
                continue;
            }
            if self.frames.is_empty() {
                // The entry frame starts at base 0 and `Return` truncates to the
                // base and pushes its value back, so after full unwinding only
                // the module result (if any) can remain.
                debug_assert!(
                    self.stack.len() <= 1,
                    "stray operands left on the stack after unwinding"
                );
                return Ok(self.stack.pop().unwrap_or(Value::Unit));
            }
            self.step()?;
        }
    }

    /// Run every task in the scheduler to completion — the *join* at a
    /// synchronous boundary (`main` awaiting a root, or `std.async.run`).
    ///
    /// The synchronous caller frame (below all tasks on the shared stack) stays
    /// exactly where it is; each task is resumed onto the stack one at a time,
    /// driven until it completes (`Return` to the sync caller) or yields again
    /// (`Suspend` re-parks it, with the round-robin continuing). When the
    /// scheduler empties the awaited future's payload is already sitting on the
    /// caller's stack where its `Await`/`Call` expects it, so `run_inner` can
    /// safely resume stepping the caller.
    fn drive_join(&mut self) -> Result<(), RuntimeErrorKind> {
        // Tasks parked on channels (0.0.4 T07) are not in the scheduler —
        // their chains live in the channel's sender/receiver queues — but
        // they are live work: keep the join going while any exist.
        while !self.scheduler.is_empty()
            || !self.waiting_join.is_empty()
            || self.has_blocked_channel_tasks()
        {
            // Drop waiter roots whose channels no longer have parked tasks:
            // without pruning the registry would grow for the program's
            // lifetime (one stale `Rc` per channel ever parked on), pinning
            // `ChannelInner` buffers that are otherwise unreachable.
            self.prune_channel_waiters();
            self.wake_ready_select_waiters();
            // Ready tasks always win; only when nothing is runnable does the
            // scheduler block on the earliest pending timer (see
            // `Scheduler::next_task`), so a task that has not yet reached its
            // own sleep is never starved behind an earlier timeout.
            let Some(task) = self.scheduler.next_task() else {
                // No ready tasks and no timers at all: nothing can ever run
                // again, so any task still parked on a channel is deadlocked
                // (T07b — no `close` in 0.0.4, so "everyone blocked" is final).
                if self.has_blocked_channel_tasks() {
                    return Err(RuntimeErrorKind::ChannelDeadlock);
                }
                // A join waiter whose pending ids can no longer run is the
                // same deadlock one level up (0.0.4 review fix): reporting it
                // beats silently dropping the parked chains (the pre-fix
                // behavior — `Ok` with a non-empty `waiting_join`).
                if !self.waiting_join.is_empty() {
                    return Err(RuntimeErrorKind::JoinDeadlock);
                }
                break;
            };
            // A completion counts against the waiter waiting for *this* task
            // (by root-frame id) — a sibling finishing at the same boundary
            // must not release a nested join early.  Captured before the
            // chain is moved onto the stack.
            let task_id = task.chain.first().map_or(0, |f| f.task_id);
            self.resume_chain(task.chain)?;
            loop {
                // The task parked on a channel: its chain moved into the
                // channel's queue (the waker owns it), so unlike a `Suspend`
                // there is no task to re-enqueue — and this is *not* a
                // completion: a nested join must not count it.
                if self.suspended_on_channel {
                    self.suspended_on_channel = false;
                    break;
                }
                if let Some(task) = self.pending.take() {
                    // A `Suspend` detached the whole task chain. If this was
                    // triggered by a nested `std.async.run` from an async body,
                    // hold the task in `waiting_join` instead of re-enqueueing.
                    match self.nested_run_expected.take() {
                        Some(ids) if !ids.is_empty() => {
                            self.waiting_join.push(JoinWait { task, pending: ids });
                        }
                        // Not a nested join, or `run([])` (nothing to wait
                        // for): the task re-enters the scheduler directly.
                        _ => self.scheduler.enqueue(task),
                    }
                    break;
                }
                match self.frames.last() {
                    // A future-marked frame is live — keep driving the task.
                    Some(f) if f.is_future => self.step()?,
                    // Back at the synchronous join caller: the task completed.
                    _ => {
                        // A `run`-spawned task (root id != 0) leaves its
                        // `unit` payload as a stray above the join caller's
                        // operand region — pop it (0.0.4 review fix). A bare
                        // awaited root (id 0) must keep its payload: it is
                        // exactly what the caller's `Await` consumes.
                        if task_id != 0 {
                            self.stack.pop();
                        }
                        self.complete_task(task_id);
                        break;
                    }
                }
            }
        }
        // The exit evaluation of the loop condition does not run the body, so
        // a final unpark inside the last iteration would leave one stale root
        // behind — prune once more on the way out.
        self.prune_channel_waiters();
        Ok(())
    }

    /// Drop `channel_waiters` roots whose channel has no parked task left
    /// (T07). A root is only needed while a chain is parked inside the
    /// `ChannelInner`; `remember_channel_waiter` re-adds one on the next park.
    fn prune_channel_waiters(&mut self) {
        self.channel_waiters.retain(|v| {
            matches!(v, Value::Channel(inner)
            if {
                let ch = inner.borrow();
                !ch.senders.is_empty() || !ch.receivers.is_empty()
            })
        });
    }

    /// Number of rooted waiter channels — test observation point for the
    /// pruning above (T07).
    #[cfg(test)]
    pub(crate) fn channel_waiter_count(&self) -> usize {
        self.channel_waiters.len()
    }

    /// Number of currently parked `Select` waiters — test observation point
    /// for wake-removal (D-T08: entries leave the registry on wake, never
    /// linger pinning channels after their task resumed).
    #[cfg(test)]
    pub(crate) fn select_waiter_count(&self) -> usize {
        self.select_waiters.len()
    }

    /// Count a completed task against the nested-join waiter waiting for it
    /// (0.0.4 T06).  A task's identity is its root frame's `task_id`, which
    /// survives every park/wake cycle; the waiter whose `pending` set contains
    /// that id loses one entry, and when its set empties the waiter's own
    /// chain re-enters the scheduler.  A completion no waiter is waiting for
    /// (a sibling task finishing at the same boundary, or a waiter itself
    /// after its join released) is simply ignored — a completion must never
    /// be counted twice, and never against the wrong join.
    fn complete_task(&mut self, task_id: u64) {
        let Some(pos) = self
            .waiting_join
            .iter()
            .position(|w| w.pending.contains(&task_id))
        else {
            return;
        };
        self.waiting_join[pos].pending.retain(|&id| id != task_id);
        if self.waiting_join[pos].pending.is_empty() {
            // All spawned tasks done; re-enqueue the waiter (moved, never
            // copied) and drop its join record.
            let wait = self.waiting_join.remove(pos);
            self.scheduler.enqueue(wait.task);
        }
    }

    /// Whether `f` executes an `async func`'s body. An async body frame is
    /// only ever installed by `resume_frame` — a direct `Call` runs
    /// `AsyncStart` at pc 0, which packages the frame into a `Future`
    /// instead — and an async fn's `code` always opens with `AsyncStart`
    /// (pinned by the lower-pass test). A *sync helper* called from a task
    /// inherits `is_future` but its code does not open with `AsyncStart`,
    /// which is exactly the distinction the `std.async.run` join contract
    /// and the `std.io.sleep` deadline guard key on: the compiler pairs
    /// those builtins with a `Suspend` in async bodies only.
    fn frame_is_async_body(&self, f: &CallFrame) -> bool {
        f.is_future
            && self.module.functions[f.func.0 as usize].code.first()
                == Some(&(Opcode::AsyncStart as u8))
    }

    /// Convenience for the innermost frame (see [`Self::frame_is_async_body`]).
    fn caller_is_async_body(&self) -> bool {
        self.frames
            .last()
            .is_some_and(|f| self.frame_is_async_body(f))
    }

    /// Join `std.async.run`'s spawned tasks *in place* — the join of a
    /// synchronous helper running inside a task (0.0.4 review fix). The
    /// helper frame cannot suspend (the compiler emits no `Suspend` there),
    /// so the builtin drives the spawned ids to completion before returning;
    /// the helper's live frames sit untouched below the driven tasks, which
    /// is why completion is detected by frame depth, not by `frames.last()`.
    ///
    /// Semantics mirror the async-body path: only the spawned ids are waited
    /// for (a sibling task keeps its scheduler slot), completions are matched
    /// by task id, a deeper nested `run` from an async body parks its caller
    /// in `waiting_join` as usual, and a spawned task blocked on a channel
    /// with nothing left to run is the T07b `ChannelDeadlock`.
    fn join_spawn_ids(&mut self, ids: Vec<u64>) -> Result<(), RuntimeErrorKind> {
        let mut pending = ids;
        // Depth of the live frames below the driven tasks (the helper and
        // everything under it). A driven task has completed when the frame
        // count returns to this depth.
        let base_depth = self.frames.len();
        while !pending.is_empty() {
            self.wake_ready_select_waiters();
            let Some(task) = self.scheduler.next_task() else {
                if self.has_blocked_channel_tasks() {
                    return Err(RuntimeErrorKind::ChannelDeadlock);
                }
                // Defensive: the static rules keep every spawned task
                // reachable (scheduler, timer, or channel queue) until it
                // completes, so an uncompletable id is malformed bytecode.
                return Err(RuntimeErrorKind::JoinDeadlock);
            };
            let task_id = task.chain.first().map_or(0, |f| f.task_id);
            self.resume_chain(task.chain)?;
            loop {
                // The task parked on a channel: its chain moved into the
                // channel's queue (the waker owns it) — not a completion.
                if self.suspended_on_channel {
                    self.suspended_on_channel = false;
                    break;
                }
                if let Some(task) = self.pending.take() {
                    // A nested `std.async.run` from an async body parks the
                    // caller in `waiting_join`, exactly as at the top-level
                    // boundary; anything else re-enters the scheduler.
                    match self.nested_run_expected.take() {
                        Some(ids) if !ids.is_empty() => {
                            self.waiting_join.push(JoinWait { task, pending: ids });
                        }
                        _ => self.scheduler.enqueue(task),
                    }
                    break;
                }
                if self.frames.len() <= base_depth {
                    // The driven task returned. Its `unit` payload is a
                    // stray above the helper's operand region — pop it so
                    // the helper continues on a clean stack.
                    self.stack.pop();
                    if pending.contains(&task_id) {
                        pending.retain(|&id| id != task_id);
                    } else {
                        // A completion no in-place join waits for (a sibling
                        // task, or a deeper nested join's waiter).
                        self.complete_task(task_id);
                    }
                    break;
                }
                self.step()?;
            }
        }
        Ok(())
    }

    /// Check if any task is blocked on a channel (waiting in senders/receivers
    /// queues). Scans the operand stack, all live frames' locals/operands,
    /// and all suspended frames in the scheduler's ready/timer queues.
    /// Returns true if at least one channel has waiters.
    fn has_blocked_channel_tasks(&self) -> bool {
        // The waiter registry roots every channel with parked tasks — a
        // parked task's own frame no longer holds the handle, so without it
        // such a channel could be unreachable from any live value.
        if self
            .channel_waiters
            .iter()
            .any(|v| self.value_has_blocked_channel(v))
        {
            return true;
        }
        // Multi-channel `Select` parkers are not in any single channel's
        // `senders`/`receivers` queues (D36 §4) — their registry is the scan.
        if !self.select_waiters.is_empty() {
            return true;
        }
        // Scan the operand stack.
        if self.stack_has_blocked_channel() {
            return true;
        }
        // Scan live call frames' locals and operands.
        for frame in &self.frames {
            let n_locals = self.func_locals(frame.func).unwrap_or(0);
            let base = frame.stack_base;
            if base + n_locals <= self.stack.len() {
                let locals = &self.stack[base..base + n_locals];
                if self.slice_has_blocked_channel(locals) {
                    return true;
                }
            }
            let operands = &self.stack[base + n_locals..];
            if self.slice_has_blocked_channel(operands) {
                return true;
            }
        }
        // Scan suspended frames in the scheduler's ready and timer queues.
        for task in self.scheduler.iter_tasks() {
            for frame in &task.chain {
                if self.frame_has_blocked_channel(frame) {
                    return true;
                }
            }
        }
        // Scan any nested-join waiters' parked chains.
        for wait in &self.waiting_join {
            for frame in &wait.task.chain {
                if self.frame_has_blocked_channel(frame) {
                    return true;
                }
            }
        }
        false
    }

    fn stack_has_blocked_channel(&self) -> bool {
        self.slice_has_blocked_channel(&self.stack)
    }

    fn slice_has_blocked_channel(&self, slice: &[Value]) -> bool {
        slice.iter().any(|v| self.value_has_blocked_channel(v))
    }

    fn frame_has_blocked_channel(&self, frame: &FutureFrame) -> bool {
        self.slice_has_blocked_channel(&frame.locals)
            || self.slice_has_blocked_channel(&frame.operands)
    }

    fn value_has_blocked_channel(&self, value: &Value) -> bool {
        match value {
            Value::Channel(inner) => {
                let ch = inner.borrow();
                !ch.senders.is_empty() || !ch.receivers.is_empty()
            }
            Value::Boxed(v) => self.value_has_blocked_channel(v),
            Value::Ok(v) => self.value_has_blocked_channel(v),
            Value::Err(v) => self.value_has_blocked_channel(v),
            Value::Struct(fields) => fields.iter().any(|f| self.value_has_blocked_channel(f)),
            Value::Arr(elems) => elems.iter().any(|e| self.value_has_blocked_channel(e)),
            // 0.0.6 T07: enum payloads are a container (see `deep_fork_kind`).
            Value::Enum { payload, .. } => {
                payload.iter().any(|p| self.value_has_blocked_channel(p))
            }
            // 0.0.11 T05: map values are a container.
            Value::Map(cell) => cell
                .data
                .values()
                .any(|v| self.value_has_blocked_channel(v)),
            Value::Range { .. } => false,
            Value::Future(f) => self.frame_has_blocked_channel(f),
            _ => false,
        }
    }

    /// Restore a suspended task chain (outermost first) as the live frames.
    ///
    /// Each frame is installed like `resume_frame` — locals/operands moved onto
    /// the top of the shared stack at whatever depth currently exists, marked
    /// `is_future`. Nested `await`s resume naturally: the outermost frame runs,
    /// and its body's own `Await`/`Poll` resumes the next frame when it reaches
    /// them. `frames` only ever holds the synchronous join caller below a
    /// single task (run_inner/drive_join framing), so a resumed chain never
    /// overlaps another task.
    fn resume_chain(&mut self, chain: Vec<FutureFrame>) -> Result<(), RuntimeErrorKind> {
        for frame in chain {
            self.resume_frame(frame)?;
        }
        Ok(())
    }

    /// Detach the running task's suspended frames from the shared stack, from
    /// the innermost frame outward, stopping at the first *synchronous* frame
    /// (a `CallFrame` with `is_future == false` — the `std.async.run` join
    /// caller or the top-level `main`). Returns the detached chain in resume
    /// order (outermost first, innermost last).
    ///
    /// This is the chain analogue of T04's single-frame `suspend_top_frame`: it
    /// keeps T04's guarantees (each value is **moved**, never copied, so a value
    /// has exactly one owner; `Drop` releases a parked task that is never
    /// resumed) but records every future frame above a synchronous boundary so a
    /// task that `await`s a nested future which suspends resumes correctly.
    fn suspend_chain(&mut self, resume_pc: usize) -> Result<Vec<FutureFrame>, RuntimeErrorKind> {
        let mut frames = Vec::new();
        let mut first = true;
        while let Some(frame) = self.frames.last() {
            if !frame.is_future {
                break;
            }
            // For the innermost frame (where Suspend fired), resume at the
            // instruction after Suspend (the passed `resume_pc`). For outer
            // frames, their `frame.ip` was already advanced by their `Await`
            // instruction, so resume at that ip.
            let this_resume_pc = if first { resume_pc } else { frame.ip };
            let resumed = self.suspend_top_frame(this_resume_pc)?;
            frames.push(resumed);
            first = false;
        }
        // Reverse the innermost-last walk into resume order (outermost first).
        // Empty means the suspend fired with no future frame live — `Suspend`
        // is only reachable from an async body (always future-marked), so this
        // is the defensive backstop for hand-written bytecode / sync misuse.
        if frames.is_empty() {
            return Err(RuntimeErrorKind::StackShape);
        }
        Ok(frames.into_iter().rev().collect())
    }

    /// Attach source location to a runtime error (0.0.2 U10).
    ///
    /// The top frame is always where the error originated: `step()` only
    /// writes `frame.ip` back on the success path, so an in-flight `ip`
    /// still names the failing instruction. `Call`/`CallValue` advance the
    /// caller's ip before invoking `call` (the callee runs from the main
    /// loop once the frame is pushed) but rewind it on failure — `call`
    /// errors happen before the new frame is pushed — so the ip names the
    /// `Call` itself. The span is the closest `span_map` entry at or before
    /// that ip — the failing instruction may itself be synthetic and carry
    /// no entry. Every lookup is defensive (`None` on miss): location is
    /// best-effort, never a second failure.
    fn locate_error(&self, kind: RuntimeErrorKind) -> RuntimeError {
        let mut err = RuntimeError::new(kind);
        let Some(frame) = self.frames.last() else {
            return err;
        };
        err.pc = Some(frame.ip as u32);
        if let Some(f) = self.module.functions.get(frame.func.0 as usize) {
            let n = f.span_map.partition_point(|e| e.offset <= frame.ip as u32);
            if let Some(entry) = n.checked_sub(1).and_then(|i| f.span_map.get(i)) {
                err.span = Some((entry.start, entry.end));
            }
            if let Ok(name) = self.func_name(frame.func) {
                err.func = Some(Box::from(name));
            }
        }
        err
    }

    /// Name of a function (for builtin dispatch and `__init__` detection).
    fn func_name(&self, fid: FuncId) -> Result<&str, RuntimeErrorKind> {
        let f = self
            .module
            .functions
            .get(fid.0 as usize)
            .ok_or(RuntimeErrorKind::FuncOutOfRange(fid))?;
        match &self.module.constants[f.name.0 as usize] {
            Const::Str(s) => Ok(s),
            _ => Err(RuntimeErrorKind::StackShape),
        }
    }

    fn current_frame_is_init(&self) -> bool {
        match self.frames.last() {
            Some(f) => self
                .func_name(f.func)
                .map(|n| n == "__init__")
                .unwrap_or(false),
            None => false,
        }
    }

    /// Invoke `fid` with `argc` arguments already on the operand stack.
    /// Builtins execute host-side; normal functions push a new frame.
    ///
    /// 0.0.8 T08 (D15): for a `CallValue` on a captured function value,
    /// `argc` counts the callee's *full* parameter list — the capture list
    /// followed by the freshly pushed stack arguments (the caller relays
    /// captures onto the stack before calling). A direct `Call` never sees
    /// captures, and a bare function value's `argc` is just its stack args,
    /// so the pre-T08 contract is unchanged there.
    pub(crate) fn call(&mut self, fid: FuncId, argc: u16) -> Result<(), RuntimeErrorKind> {
        let func = self
            .module
            .functions
            .get(fid.0 as usize)
            .ok_or(RuntimeErrorKind::FuncOutOfRange(fid))?
            .clone();
        if func.params != argc {
            return Err(RuntimeErrorKind::StackShape);
        }
        if func.is_builtin {
            let name = self.func_name(fid)?.to_string();
            let args: Vec<Value> = (0..argc)
                .map(|_| self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow))
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .rev()
                .collect();
            let ret = self.exec_builtin(&name, args)?;
            self.stack.push(ret);
            return Ok(());
        }
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(RuntimeErrorKind::CallDepthExceeded);
        }
        let base = self.stack.len() - argc as usize;
        // Reserve slots for locals beyond the parameters.
        if (func.locals as usize) < argc as usize {
            return Err(RuntimeErrorKind::StackShape);
        }
        self.stack.resize(base + func.locals as usize, Value::Unit);
        // Inherit `is_future` from the caller: a sync function called from an
        // async task is part of that task and must be suspended along with it
        // so that nested `await`s in the callee suspend the entire chain.
        let is_future = self.frames.last().map(|f| f.is_future).unwrap_or(false);
        self.frames.push(CallFrame {
            func: fid,
            ip: 0,
            stack_base: base,
            is_future,
            // Task identity stays on the chain's root frame (installed by
            // `resume_frame` from a spawned `Future`); an ordinary call is
            // never the root.
            task_id: 0,
        });
        Ok(())
    }

    /// `Func::locals` of `fid`, the width a frame's local area must have.
    fn func_locals(&self, fid: FuncId) -> Result<usize, RuntimeErrorKind> {
        let f = self
            .module
            .functions
            .get(fid.0 as usize)
            .ok_or(RuntimeErrorKind::FuncOutOfRange(fid))?;
        Ok(f.locals as usize)
    }

    /// Snapshot the innermost frame into a [`FutureFrame`] and detach it
    /// (0.0.4 T04, D1) — the mechanism behind `Suspend` (T05).
    ///
    /// `resume_pc` is where the frame continues: the instruction *after* the
    /// suspension point, which the dispatch already knows because it decoded
    /// the operands.  The frame's local slots and its operand suffix are
    /// **moved** out of the shared stack, never copied, so each value keeps
    /// exactly one owner; if the future is dropped instead of resumed, Rust
    /// `Drop` releases them (BYTECODE.md §3.2: no GC).
    ///
    /// The frame must be the innermost one: `Suspend` is an instruction of the
    /// async function itself, so no callee frame can be live above it.  A
    /// borrow handle can never appear in the snapshot (D2 rejects `ref` inside
    /// an async fn); the assertion is the guard for hand-written bytecode.
    pub fn suspend_top_frame(&mut self, resume_pc: usize) -> Result<FutureFrame, RuntimeErrorKind> {
        let frame = self.frames.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let n_locals = self.func_locals(frame.func)?;
        if frame.stack_base + n_locals > self.stack.len() {
            return Err(RuntimeErrorKind::StackShape);
        }
        let mut locals = self.stack.split_off(frame.stack_base);
        let operands = locals.split_off(n_locals);
        debug_assert!(
            !locals
                .iter()
                .chain(operands.iter())
                .any(|v| matches!(v, Value::Ref { .. })),
            "a suspended frame must not capture a borrow handle: Ref stores an absolute \
             operand-stack index that cannot survive a snapshot (D2 rejects ref in async fn)"
        );
        Ok(FutureFrame {
            func: frame.func,
            resume_pc,
            locals,
            operands,
            state: FutureState::Resumable,
            // Preserve the task id: the chain's outermost frame is the task
            // root, and its id must survive every snapshot/resume round trip
            // for nested joins to recognize their spawned tasks.
            task_id: frame.task_id,
        })
    }

    /// Restore a [`FutureFrame`] as the innermost call frame (0.0.4 T04).
    ///
    /// The snapshot's locals and operands move onto the top of the shared
    /// stack at *whatever depth the stack currently has*, and the new
    /// `CallFrame::stack_base` is computed from that.  Because the frame stores
    /// no `stack_base`, resuming at a different depth — or later on another
    /// worker thread (T06) — is sound.
    ///
    /// Only a [`FutureState::Resumable`] frame may be restored: a `Future` is
    /// driven once (PLAN §3.3), so resuming a completed or failed frame is the
    /// defensive [`RuntimeErrorKind::FutureNotResumable`].
    pub fn resume_frame(&mut self, frame: FutureFrame) -> Result<(), RuntimeErrorKind> {
        if !matches!(frame.state, FutureState::Resumable) {
            return Err(RuntimeErrorKind::FutureNotResumable);
        }
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(RuntimeErrorKind::CallDepthExceeded);
        }
        let n_locals = self.func_locals(frame.func)?;
        // Defensive: snapshots are produced by `suspend_top_frame` or by the
        // async call itself, both sized from `Func::locals`.
        if frame.locals.len() != n_locals {
            return Err(RuntimeErrorKind::StackShape);
        }
        let stack_base = self.stack.len();
        self.frames.push(CallFrame {
            func: frame.func,
            ip: frame.resume_pc,
            stack_base,
            // A `FutureFrame` only ever comes from `suspend_chain` (which walks
            // the live `is_future` frames) or from `AsyncStart` (an async body),
            // so a restored frame is always part of a task's suspendable chain —
            // including a synchronous frame the chain swallowed because it was
            // called from an async body.
            is_future: true,
            // `0` for a not-yet-spawned frame (`AsyncStart`); a snapshot of a
            // task root carries its spawned id through.
            task_id: frame.task_id,
        });
        let mut locals = frame.locals;
        self.stack.append(&mut locals);
        self.stack.extend(frame.operands);
        Ok(())
    }

    /// Runs `f` with the string payload of `args[0]` — the argument shape
    /// of every one-string builtin; any other shape is `StackShape`. The
    /// closure keeps the borrow inside this call: a `ref` argument whose
    /// pointee is a promoted `Cell` resolves to an owned temporary in
    /// `read_ref`, so a `&str` cannot be returned past this frame.
    fn with_str(
        &self,
        args: &[Value],
        f: impl FnOnce(&str) -> Result<Value, RuntimeErrorKind>,
    ) -> Result<Value, RuntimeErrorKind> {
        match self.read_ref(&args[0])?.as_value() {
            Value::Str(s) => f(s.as_ref()),
            _ => Err(RuntimeErrorKind::StackShape),
        }
    }

    /// Runs `f` with the string payloads of `args[0]` / `args[1]` — the
    /// argument shape of every two-string builtin; any other shape is
    /// `StackShape`. Same borrow rule as `with_str`.
    fn with_two_strs(
        &self,
        args: &[Value],
        f: impl FnOnce(&str, &str) -> Result<Value, RuntimeErrorKind>,
    ) -> Result<Value, RuntimeErrorKind> {
        let a = self.read_ref(&args[0])?;
        let b = self.read_ref(&args[1])?;
        match (a.as_value(), b.as_value()) {
            (Value::Str(s), Value::Str(needle)) => f(s.as_ref(), needle.as_ref()),
            _ => Err(RuntimeErrorKind::StackShape),
        }
    }

    fn exec_builtin(&mut self, name: &str, args: Vec<Value>) -> Result<Value, RuntimeErrorKind> {
        match name {
            "print" => {
                // 0.0.2 U13: scalar rendering shares `fmt_scalar` with `ToStr`
                // so print and `as string` can never drift apart. Non-scalar,
                // non-string values still fall back to `Display` until U04
                // tightens the typeck side to `string`-only.
                let line: String = args
                    .iter()
                    .map(|a| {
                        // A borrowed argument (`ref T` parameter read, U09)
                        // arrives as a handle — dereference before formatting
                        // or it would print the opaque `<ref>`.
                        let v = self.read_ref(a)?;
                        Ok(match v.as_value() {
                            Value::Str(s) => s.to_string(),
                            other => fmt_scalar(other).unwrap_or_else(|| other.to_string()),
                        })
                    })
                    .collect::<Result<Vec<_>, RuntimeErrorKind>>()?
                    .join("");
                self.emit_line(&line);
                Ok(Value::Unit)
            }
            // 0.0.3 V06 intrinsics (D8): only what Fleen cannot express is
            // host-side — standard input/output, the OS process interface,
            // the clock, and the math/string primitives with no source
            // syntax. Signatures come from `typeck/builtins.rs`.
            "std.io.println" => {
                let line: String = args
                    .iter()
                    .map(|a| {
                        let v = self.read_ref(a)?;
                        Ok(match v.as_value() {
                            Value::Str(s) => s.to_string(),
                            other => fmt_scalar(other).unwrap_or_else(|| other.to_string()),
                        })
                    })
                    .collect::<Result<Vec<_>, RuntimeErrorKind>>()?
                    .join("");
                self.emit_line(&line);
                Ok(Value::Unit)
            }
            "std.io.read_line" => {
                // T16 (D8, wasm playground): interactive input is not available
                // in the browser; the stub returns an empty string. Native
                // behavior is unchanged.
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = &args;
                    Ok(Value::Str("".into()))
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let mut buf = String::new();
                    match std::io::stdin().read_line(&mut buf) {
                        Ok(_) => {
                            // Strip the trailing newline (and a carriage return
                            // from CRLF input); EOF yields the empty string.
                            let line = buf.trim_end_matches('\n').trim_end_matches('\r');
                            Ok(Value::Str(line.into()))
                        }
                        Err(_) => Ok(Value::Str("".into())),
                    }
                }
            }
            "std.str.len" => self.with_str(&args, |s| Ok(Value::Int(s.chars().count() as i64))),
            "std.str.concat" => self.with_two_strs(&args, |a, b| {
                let mut joined = String::with_capacity(a.len() + b.len());
                joined.push_str(a);
                joined.push_str(b);
                Ok(Value::Str(joined.into()))
            }),
            "std.str.split" => self.with_two_strs(&args, |s, sep| {
                let parts: Vec<Value> = s.split(sep).map(|p| Value::Str(p.into())).collect();
                Ok(Value::Arr(parts.into_boxed_slice()))
            }),
            // 0.0.9 T05 (D3): the std.str batch. Arguments are plain strings
            // (they cannot carry a Future/Channel), so — unlike the
            // `std.arr.*` group — no deep-fork guard is needed here. Failure
            // is a value (`Value::Err`), never a panic or a runtime error.
            // The index unit is Unicode scalar values, matching
            // `std.str.len`.
            // Rust's `i64::from_str` grammar: optional leading `-`/`+`,
            // decimal only, no surrounding whitespace. Overflow and
            // non-numeric input are `Err` values (IAdd's checked-overflow
            // posture), never a wrap.
            "std.str.parse_int" => self.with_str(&args, |s| match s.parse::<i64>() {
                Ok(n) => Ok(Value::Ok(Box::new(Value::Int(n)))),
                Err(_) => Ok(Value::Err(Box::new(Value::Str(
                    format!("invalid int: {s}").into(),
                )))),
            }),
            "std.str.parse_float" => self.with_str(&args, |s| match s.parse::<f64>() {
                Ok(x) => Ok(Value::Ok(Box::new(Value::Float(x)))),
                Err(_) => Ok(Value::Err(Box::new(Value::Str(
                    format!("invalid float: {s}").into(),
                )))),
            }),
            // Unicode whitespace (`char::is_whitespace` — the set Rust's
            // `str::trim` uses).
            "std.str.trim" => self.with_str(&args, |s| Ok(Value::Str(s.trim().into()))),
            // The empty needle is contained in every string.
            "std.str.contains" => {
                self.with_two_strs(&args, |s, needle| Ok(Value::Bool(s.contains(needle))))
            }
            // The empty needle matches every string.
            "std.str.starts_with" => {
                self.with_two_strs(&args, |s, needle| Ok(Value::Bool(s.starts_with(needle))))
            }
            "std.str.ends_with" => {
                self.with_two_strs(&args, |s, needle| Ok(Value::Bool(s.ends_with(needle))))
            }
            "std.str.index_of" => self.with_two_strs(&args, |s, needle| {
                // D3: the result counts Unicode scalar values (the same
                // unit as `std.str.len`), so the byte offset `find`
                // returns is converted through the chars preceding the
                // match. The empty needle is found at `Ok(0)`.
                match s.find(needle) {
                    Some(byte) => Ok(Value::Ok(Box::new(Value::Int(
                        s[..byte].chars().count() as i64
                    )))),
                    None => Ok(Value::Err(Box::new(Value::Str(
                        format!("substring not found: {needle}").into(),
                    )))),
                }
            }),
            "std.str.replace" => match (
                self.read_ref(&args[0])?.as_value(),
                self.read_ref(&args[1])?.as_value(),
                self.read_ref(&args[2])?.as_value(),
            ) {
                (Value::Str(s), Value::Str(from), Value::Str(to)) => {
                    // Empty-needle decision (T05): an empty pattern replaces
                    // nothing — the string is returned unchanged. This
                    // deliberately deviates from Rust's `str::replace`,
                    // which would insert `to` at every char boundary; the
                    // insertion surprise is not wanted here (pinned by
                    // `std_str_replace_empty_pattern_is_no_op`).
                    if from.is_empty() {
                        Ok(Value::Str(s.clone()))
                    } else {
                        Ok(Value::Str(s.replace(from.as_ref(), to.as_ref()).into()))
                    }
                }
                _ => Err(RuntimeErrorKind::StackShape),
            },
            // 0.1.0 C-T03 (D21/D22/D35): scalar-indexed slicing. Bounds are
            // checked in the D35 order; failures are `Err` values (D24).
            "std.str.substring" => match (
                self.read_ref(&args[0])?.as_value(),
                self.read_ref(&args[1])?.as_value(),
                self.read_ref(&args[2])?.as_value(),
            ) {
                (Value::Str(s), Value::Int(start), Value::Int(end)) => {
                    let (start, end) = (*start, *end);
                    let len = s.chars().count() as i64;
                    if end < start {
                        Ok(err_value(format!("invalid range: {start}..{end}")))
                    } else if start < 0 || start > len {
                        Ok(err_value(format!("index out of range: {start}")))
                    } else if end < 0 || end > len {
                        Ok(err_value(format!("index out of range: {end}")))
                    } else {
                        let out: String = s
                            .chars()
                            .skip(start as usize)
                            .take((end - start) as usize)
                            .collect();
                        Ok(Value::Ok(Box::new(Value::Str(out.into()))))
                    }
                }
                _ => Err(RuntimeErrorKind::StackShape),
            },
            // D35 order: negative length, negative start, upper bound;
            // the upper-bound message names `start + len`.
            "std.str.slice" => match (
                self.read_ref(&args[0])?.as_value(),
                self.read_ref(&args[1])?.as_value(),
                self.read_ref(&args[2])?.as_value(),
            ) {
                (Value::Str(s), Value::Int(start), Value::Int(len)) => {
                    let (start, len) = (*start, *len);
                    let n = s.chars().count() as i64;
                    if len < 0 {
                        Ok(err_value(format!("negative length: {len}")))
                    } else if start < 0 {
                        Ok(err_value(format!("index out of range: {start}")))
                    } else {
                        // Saturating: an overflowing start+len is out of range,
                        // never a panic (D24).
                        let end = start.saturating_add(len);
                        if end > n {
                            Ok(err_value(format!("index out of range: {end}")))
                        } else {
                            let out: String =
                                s.chars().skip(start as usize).take(len as usize).collect();
                            Ok(Value::Ok(Box::new(Value::Str(out.into()))))
                        }
                    }
                }
                _ => Err(RuntimeErrorKind::StackShape),
            },
            // D23: one string per Unicode scalar; cannot fail.
            "std.str.chars" => self.with_str(&args, |s| {
                let out: Vec<Value> = s
                    .chars()
                    .map(|c| Value::Str(c.to_string().into()))
                    .collect();
                Ok(Value::Arr(out.into_boxed_slice()))
            }),
            "std.num.sqrt" => match self.read_ref(&args[0])?.as_value() {
                Value::Float(x) => Ok(Value::Float(x.sqrt())),
                _ => Err(RuntimeErrorKind::StackShape),
            },
            "std.num.floor" => match self.read_ref(&args[0])?.as_value() {
                Value::Float(x) => Ok(Value::Int(x.floor() as i64)),
                _ => Err(RuntimeErrorKind::StackShape),
            },
            "std.os.args" => {
                let args: Vec<Value> = self
                    .program_args
                    .iter()
                    .map(|a| Value::Str(a.as_str().into()))
                    .collect();
                Ok(Value::Arr(args.into_boxed_slice()))
            }
            "std.os.exit" => match &args[0] {
                Value::Int(code) => Err(RuntimeErrorKind::Exit(*code)),
                _ => Err(RuntimeErrorKind::StackShape),
            },
            "std.time.now_millis" => {
                #[cfg(target_arch = "wasm32")]
                {
                    Ok(Value::Int(0))
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
                        Ok(d) => Ok(Value::Int(d.as_millis() as i64)),
                        Err(_) => Ok(Value::Int(0)),
                    }
                }
            }
            // 0.0.4 T06: cooperative executor builtins. `std.async.run` spawns
            // multiple root tasks; `std.io.sleep`/`std.async.yield_now` suspect
            // the running task (the compiler emits a `Suspend` right after their
            // call inside an async body — see `fleen-compiler/src/lower` — and
            // the VM's `Suspend` dispatch + `run_inner` park the task).
            "std.async.run" => {
                // `run(tasks: [Future<unit>])`: hand every element to the
                // scheduler as a ready root task and signal a join. Each `Future`
                // owns a not-yet-started or suspended `FutureFrame`; we move the
                // frames out of the argument array (never copy — a Future is
                // non-Copy and holds lifted suspend state, D1). Typeck guarantees
                // `[Future<unit>]`, so a non-Future element is malformed/defensive.
                let mut elems = match args.into_iter().next() {
                    Some(Value::Arr(elems)) => elems.into_vec(),
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                // Give each spawned root a task id (its chain's root frame
                // carries it across every park/wake cycle) and remember the
                // ids as the join's pending set — completions are matched by
                // id, never by counting, so a sibling finishing at the same
                // boundary cannot release the join early.
                let mut spawned_ids = Vec::with_capacity(elems.len());
                for elem in elems.drain(..) {
                    let Value::Future(boxed) = elem else {
                        return Err(RuntimeErrorKind::StackShape);
                    };
                    let mut frame = *boxed;
                    self.next_task_id += 1;
                    let id = self.next_task_id;
                    frame.task_id = id;
                    spawned_ids.push(id);
                    self.scheduler.push_ready(Task {
                        chain: vec![frame],
                        ready_at_ms: None,
                    });
                }
                // The join expectation is armed only when the caller is an
                // *async body* — the compiler emits the pairing `Suspend`
                // immediately after this call in async bodies only (T06
                // contract), and that Suspend parks the caller so `run_inner`
                // builds the `JoinWait` (setting `need_join` itself). Signaling
                // here instead would start `drive_join` while the caller is
                // still a live frame: the spawned tasks would complete "into"
                // the future-marked caller (never counted by the JoinWait),
                // and the caller's own Suspend would then create a JoinWait
                // that never fills — the caller parks forever and the
                // awaiting caller below loses its value (a StackShape at the
                // next store). A *sync helper* running inside a task also
                // inherits `is_future`, but it emits no `Suspend` — arming
                // the expectation there would strand the ids until some
                // unrelated task's `Suspend` consumed them (the review-found
                // join-contract break), so its join happens in place below.
                if self.caller_is_async_body() {
                    self.nested_run_expected = Some(spawned_ids);
                } else if self.frames.last().is_some_and(|f| f.is_future) {
                    // Synchronous helper inside a task: the frame cannot
                    // suspend, so join right here — drive the spawned ids to
                    // completion before the builtin returns. The helper's
                    // live frames sit untouched below the driven tasks.
                    self.join_spawn_ids(spawned_ids)?;
                } else {
                    // Synchronous caller (main): nothing will park it, so the
                    // join must be signaled by the builtin itself.
                    self.need_join = true;
                }
                Ok(Value::Unit)
            }
            "std.io.sleep" => {
                // `sleep(n: int)` — awaitable timer. Record the wake deadline for
                // the task that runs the immediately-following `Suspend`; the
                // `run_inner`/`drive_join` park step copies it onto the parked
                // task. Only set when executing inside an async (future-marked)
                // frame — a synchronous caller of `sleep` (the compiler emits no
                // `Suspend`) is a no-op, and this guard keeps a stale deadline
                // from leaking into a later unrelated suspension. Returns `unit`.
                let millis = match args.first() {
                    Some(Value::Int(n)) if *n >= 0 => *n,
                    // Negative (or non-int) sleep behaves as a zero delay; typeck
                    // guarantees an int, so a non-int is defensive.
                    Some(Value::Int(_)) => 0,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                // Record the deadline only when executing an async *body* —
                // the compiler emits the pairing `Suspend` there and nowhere
                // else, so a deadline keyed to a sync frame (even one that
                // inherited `is_future` from an async caller) could never be
                // consumed. A synchronous caller of `sleep` is a no-op.
                if let Some(frame) = self.frames.last().filter(|f| self.frame_is_async_body(f)) {
                    // Record the deadline keyed by the exact suspension point:
                    // (function id, instruction pointer of the Suspend that follows).
                    // The Call to sleep has already advanced the caller's ip to the
                    // next instruction (the Suspend), so `frame.ip` is that ip.
                    let fid = frame.func.0 as usize;
                    let ip = frame.ip;
                    // T16 (D8, wasm playground): timers return immediately in the
                    // browser. Use a sentinel so `Suspend` continues without
                    // parking/yielding, matching "immediately returns" while the
                    // native path keeps a real cooperative deadline.
                    #[cfg(target_arch = "wasm32")]
                    let deadline = {
                        let _ = millis;
                        i64::MIN
                    };
                    #[cfg(not(target_arch = "wasm32"))]
                    let deadline = self.now_mono_ms() + millis;
                    self.sleep_deadline = Some((fid, ip, deadline));
                }
                Ok(Value::Unit)
            }
            "std.async.yield_now" => {
                // Cooperative yield: no deadline, so the task is immediately
                // re-runnable — the scheduler round-robins to the next task
                // before coming back. Runs inside an async body.
                Ok(Value::Unit)
            }
            "std.arr.len" => match self.read_ref(&args[0])?.as_value() {
                Value::Arr(elems) => Ok(Value::Int(elems.len() as i64)),
                _ => Err(RuntimeErrorKind::StackShape),
            },
            "std.arr.get" | "std.arr.push" | "std.arr.set" | "std.arr.concat"
            | "std.arr.flatten" => {
                // These builtins copy their arguments (whole-array `to_vec`
                // or an element clone). The schematic/fixed arg guards reject
                // future-typed *bare reads*, but a `move`'d array whose
                // elements carry a Future inside an `Ok` wrapper (or a
                // Channel) passes them — the copy happens here, so the deep
                // backstop lives here (0.0.4 review fix).
                for arg in &args {
                    reject_deep_fork_unconditional(arg)?;
                }
                match name {
                    "std.arr.get" => self.builtin_arr_get(&args),
                    "std.arr.push" => self.builtin_arr_push(&args),
                    "std.arr.concat" => self.builtin_arr_concat(&args),
                    "std.arr.flatten" => self.builtin_arr_flatten(&args),
                    _ => self.builtin_arr_set(&args),
                }
            }
            // 0.0.11 T05: std.map intrinsics.
            "std.map.get" | "std.map.insert" | "std.map.remove" | "std.map.contains"
            | "std.map.keys" | "std.map.values" | "std.map.len" | "std.map.clone"
            | "std.map.entries" => {
                // All args are copied (whole-map clone or element clone).
                // Deep-fork backstop for any Future/channel/ptr buried in
                // map values (D6).
                for arg in &args {
                    reject_deep_fork_unconditional(arg)?;
                }
                match name {
                    "std.map.get" => self.builtin_map_get(&args),
                    "std.map.insert" => self.builtin_map_insert(&args),
                    "std.map.remove" => self.builtin_map_remove(&args),
                    "std.map.contains" => self.builtin_map_contains(&args),
                    "std.map.keys" => self.builtin_map_keys(&args),
                    "std.map.values" => self.builtin_map_values(&args),
                    "std.map.len" => self.builtin_map_len(&args),
                    "std.map.entries" => self.builtin_map_entries(&args),
                    _ => self.builtin_map_clone(&args),
                }
            }
            // 0.0.8 T09: `range` / `range_from` and the inline-iteration
            // helpers fold to dedicated bytecode only at a full-arity call
            // site. As first-class values (a curried partial like
            // `range_from(0)`, or a bare `f = range_from`) they travel as a
            // captured `Value::Func` and reach the VM through `CallValue`
            // (D8: `PartialApply` emits `LoadFunc`; "the VM decides how to
            // execute it"). Before this arm they fell into the
            // `UnknownBuiltin` fallthrough, so every captured value of these
            // builtins failed at its final call. The semantics below mirror
            // `lower_inline_iter` (compiler/src/lower/mod.rs) so a captured
            // call produces exactly what the folded form would.
            "range"
            | "range_from"
            | "std.collection.range.range"
            | "std.collection.range.range_from" => {
                // `range(n)` → `range_from(0, n)`; both args are ints and
                // arrive in source order `[start, end]`.
                let (start, end) = match (args.first(), args.get(1)) {
                    (Some(Value::Int(s)), Some(Value::Int(e))) => (*s, *e),
                    (Some(Value::Int(n)), None) => (0, *n),
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                Ok(Value::Range { start, end })
            }
            "std.collection.iter.map"
            | "std.collection.iter.filter"
            | "std.collection.iter.foldl"
            | "std.collection.iter.foldr"
            | "std.collection.iter.take" => self.exec_captured_inline_iter(name, args),
            _ => Err(RuntimeErrorKind::UnknownBuiltin(name.to_string())),
        }
    }

    /// `range_from(0)(5)` and friends land here with the *full* argument
    /// list (captures + stack args merged by `call`), so the helpers run
    /// the same walk the compiler's folded form emits.
    ///
    /// The user-supplied callable (`f`) in `map`/`filter`/`foldl`/`foldr`
    /// may itself be an `async func`'s function value; its call returns a
    /// `Future`, not the result, so [`Self::call_captured_fn`] drives the
    /// future to completion with the same nested-stepping `Await` uses. The
    /// drive shares this Vm's `frames`/`stack`, so a `Suspend` inside the
    /// helper parks the *whole* task via the caller's existing
    /// need_join/pending plumbing and resumes through the normal chain —
    /// exactly what an inline `await` does in a sync-called async body.
    ///
    /// Elements and accumulator values are copied into fresh storage, so
    /// each carries the unconditional deep-fork guard used by `std.arr.*`.
    fn exec_captured_inline_iter(
        &mut self,
        name: &str,
        args: Vec<Value>,
    ) -> Result<Value, RuntimeErrorKind> {
        // Read the array through its (defensive) ref handle first.
        let xs: Vec<Value> = match self.read_ref(&args[0])?.as_value() {
            Value::Arr(elems) => elems.to_vec(),
            _ => return Err(RuntimeErrorKind::StackShape),
        };
        for v in &xs {
            reject_deep_fork_unconditional(v)?;
        }
        match name {
            "std.collection.iter.take" => {
                // `take([T0], int) -> [T0]`: `min(n, len(xs))` elements.
                let n = match args.get(1) {
                    Some(Value::Int(n)) => *n,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                let take = if n < 0 { 0 } else { n as usize };
                Ok(Value::Arr(
                    xs.into_iter()
                        .take(take)
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                ))
            }
            "std.collection.iter.map" => {
                let f = args.get(1).cloned().ok_or(RuntimeErrorKind::StackShape)?;
                let mut out: Vec<Value> = Vec::with_capacity(xs.len());
                for v in xs {
                    let mapped = self.call_captured_fn(&f, vec![v])?;
                    reject_deep_fork_unconditional(&mapped)?;
                    out.push(mapped);
                }
                Ok(Value::Arr(out.into_boxed_slice()))
            }
            "std.collection.iter.filter" => {
                let f = args.get(1).cloned().ok_or(RuntimeErrorKind::StackShape)?;
                let mut out: Vec<Value> = Vec::new();
                for v in xs {
                    let keep = self.call_captured_fn(&f, vec![v.clone()])?;
                    // The predicate result is a `bool`; anything else is a
                    // defensive shape error (typeck pins the param type).
                    let keep = match keep {
                        Value::Bool(b) => b,
                        _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                    };
                    if keep {
                        out.push(v);
                    }
                }
                Ok(Value::Arr(out.into_boxed_slice()))
            }
            "std.collection.iter.foldl" | "std.collection.iter.foldr" => {
                let f = args.get(2).cloned().ok_or(RuntimeErrorKind::StackShape)?;
                let mut acc = args.get(1).cloned().ok_or(RuntimeErrorKind::StackShape)?;
                reject_deep_fork_unconditional(&acc)?;
                if name.ends_with("foldl") {
                    for v in xs {
                        // `f(acc, elem)`
                        acc = self.call_captured_fn(&f, vec![acc, v])?;
                        reject_deep_fork_unconditional(&acc)?;
                    }
                } else {
                    // foldr walks backward; `f(elem, acc)`.
                    for v in xs.into_iter().rev() {
                        acc = self.call_captured_fn(&f, vec![v, acc])?;
                        reject_deep_fork_unconditional(&acc)?;
                    }
                }
                Ok(acc)
            }
            _ => Err(RuntimeErrorKind::UnknownBuiltin(name.to_string())),
        }
    }

    /// Call a captured user function `f(args...)` to completion, driving an
    /// async callee's `Future` through the same nested-step loop `Await`
    /// uses. The call shares this Vm's `frames`/`stack`; on error the caller
    /// (`exec_builtin`) propagates and the outer step unwinds.
    /// Call a captured user function `f(args...)` to completion.
    ///
    /// Used by the captured `map`/`filter`/`foldl`/`foldr` helpers, whose
    /// callee is whatever callable the caller supplied. The call shares this
    /// Vm's `frames`/`stack` and is driven with the same `step()` loop
    /// `drive_join` uses; the frame count is measured *before* the call so a
    /// builtin callee (which never pushes a frame) and a user callee (which
    /// pushes one and unwinds it on `Return`) both terminate correctly.
    ///
    /// An `async func` value in the slot is unreachable for type-checked
    /// code: its result would be a `Future` flowing into the result array /
    /// accumulator, which typeck rejects (arrays and enum payloads refuse a
    /// `Future` element). Should it arrive anyway, the loop returns the
    /// `Future` and the caller's `reject_deep_fork_unconditional` turns it
    /// into `FutureNotClonable` — a defensive error, never a wrong result.
    fn call_captured_fn(&mut self, f: &Value, args: Vec<Value>) -> Result<Value, RuntimeErrorKind> {
        let Value::Func { id: fid, captures } = f else {
            // A non-callable in the slot is a defensive shape error; typeck
            // pins the parameter to a function type.
            return Err(RuntimeErrorKind::ArithTypeMismatch);
        };
        for a in &args {
            reject_deep_fork_unconditional(a)?;
        }
        let argc =
            u16::try_from(captures.len() + args.len()).map_err(|_| RuntimeErrorKind::StackShape)?;
        for c in captures.iter() {
            reject_deep_fork_unconditional(c)?;
            self.stack.push(c.clone());
        }
        for a in args {
            self.stack.push(a);
        }
        // Frame depth before the call: the drive loop stops once the callee's
        // frame (pushed by a user callee) unwinds back below this line. A
        // builtin callee never pushes one, so it completes inside `call` and
        // the loop exits immediately.
        let depth_before = self.frames.len();
        self.call(*fid, argc)?;
        loop {
            if self.frames.len() <= depth_before {
                break;
            }
            // A suspension is only reachable from an async body; a sync
            // callee cannot park. Backstop rather than corrupt the stack.
            if self.pending.is_some() || self.suspended_on_channel {
                return Err(RuntimeErrorKind::StackShape);
            }
            self.step()?;
        }
        self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)
    }

    /// `std.arr.get` — element read as a `Result` value (D3: out of bounds
    /// is a value, not a crash). The deep-fork guard on the arguments runs
    /// in the dispatch arm above.
    fn builtin_arr_get(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        match (self.read_ref(&args[0])?.as_value(), &args[1]) {
            (Value::Arr(elems), Value::Int(i)) => {
                match elems.get(*i as usize).filter(|_| *i >= 0) {
                    // The element result is a copy (the array is untouched);
                    // a Future inside would be a forked frame and a Channel
                    // an alias without `split` — guarded above.
                    Some(v) => Ok(Value::Ok(Box::new(v.clone()))),
                    None => Ok(Value::Err(Box::new(Value::Str(
                        format!("index {i} out of range (array length {})", elems.len()).into(),
                    )))),
                }
            }
            _ => Err(RuntimeErrorKind::StackShape),
        }
    }

    /// `std.arr.set` — arrays are owned (D3): a fresh array with the slot
    /// replaced.
    fn builtin_arr_set(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        let elems: Vec<Value> = match self.read_ref(&args[0])?.as_value() {
            Value::Arr(elems) => elems.to_vec(),
            _ => return Err(RuntimeErrorKind::StackShape),
        };
        let (&Value::Int(i), v) = (&args[1], &args[2]) else {
            return Err(RuntimeErrorKind::StackShape);
        };
        // The negative/overflow case fails the index conversion the same way
        // as a too-large index.
        let idx = usize::try_from(i).map_err(|_| self.arr_index_error(i, elems.len()))?;
        let mut elems = elems;
        if idx >= elems.len() {
            return Err(self.arr_index_error(i, elems.len()));
        }
        elems[idx] = v.clone();
        Ok(Value::Arr(elems.into_boxed_slice()))
    }

    /// `std.arr.push` — arrays are owned (D3): a fresh array with the
    /// element appended.
    fn builtin_arr_push(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        let mut elems: Vec<Value> = match self.read_ref(&args[0])?.as_value() {
            Value::Arr(elems) => elems.to_vec(),
            _ => return Err(RuntimeErrorKind::StackShape),
        };
        elems.push(args[1].clone());
        Ok(Value::Arr(elems.into_boxed_slice()))
    }

    /// `std.arr.concat` — arrays are owned (D3): a fresh array with the
    /// second array's elements appended after the first's (0.0.6 T07, D5).
    /// Neither argument is mutated.
    fn builtin_arr_concat(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        let mut elems: Vec<Value> = match self.read_ref(&args[0])?.as_value() {
            Value::Arr(elems) => elems.to_vec(),
            _ => return Err(RuntimeErrorKind::StackShape),
        };
        match self.read_ref(&args[1])?.as_value() {
            Value::Arr(rest) => elems.extend(rest.iter().cloned()),
            _ => return Err(RuntimeErrorKind::StackShape),
        }
        Ok(Value::Arr(elems.into_boxed_slice()))
    }

    /// `std.arr.flatten` — arrays are owned (D3): a fresh array of the
    /// inner elements, one level of nesting removed (0.0.6 T07, D5). The
    /// schematic signature `[[T]] -> [T]` is checked by typeck; a
    /// non-array element here is defensive (`StackShape`).
    fn builtin_arr_flatten(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        let binding = self.read_ref(&args[0])?;
        let outer = match binding.as_value() {
            Value::Arr(elems) => elems,
            _ => return Err(RuntimeErrorKind::StackShape),
        };
        let mut elems: Vec<Value> = Vec::new();
        for inner in outer {
            match self.read_ref(inner)?.as_value() {
                Value::Arr(parts) => elems.extend(parts.iter().cloned()),
                _ => return Err(RuntimeErrorKind::StackShape),
            }
        }
        Ok(Value::Arr(elems.into_boxed_slice()))
    }

    // 0.0.11 T05: std.map intrinsic implementations (D3/D5/D8).

    /// `std.map.get(m, k)` → `Result[V, string]`.
    fn builtin_map_get(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        let map_key = MapKey(args[1].clone());
        match cell.data.get(&map_key) {
            Some(v) => Ok(Value::Ok(Box::new(v.clone()))),
            None => Ok(Value::Err(Box::new(Value::Str("key not found".into())))),
        }
    }

    /// `std.map.insert(m, k, v)` → fresh map with (k,v) inserted/updated.
    ///
    /// The `MapKey` type is restricted to int/bool/string by typeck (D5),
    /// so the interior-mutability-bearing `Value` variants can never be
    /// map keys at runtime.
    #[allow(clippy::mutable_key_type)]
    fn builtin_map_insert(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        let mut order = cell.order.clone();
        let mut data = cell.data.clone();
        map_upsert_entry(&mut order, &mut data, args[1].clone(), args[2].clone());
        Ok(Value::Map(Box::new(MapCell { order, data })))
    }

    /// `std.map.remove(m, k)` → fresh map with k removed.
    #[allow(clippy::mutable_key_type)]
    fn builtin_map_remove(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        let map_key = MapKey(args[1].clone());
        if cell.data.contains_key(&map_key) {
            let order: Vec<Value> = cell
                .order
                .iter()
                .filter(|k| match (k, &map_key) {
                    (Value::Int(a), MapKey(Value::Int(b))) => a != b,
                    (Value::Bool(a), MapKey(Value::Bool(b))) => a != b,
                    (Value::Str(a), MapKey(Value::Str(b))) => a != b,
                    _ => true,
                })
                .cloned()
                .collect();
            let mut data = cell.data.clone();
            data.remove(&map_key);
            Ok(Value::Map(Box::new(MapCell { order, data })))
        } else {
            Ok(Value::Map(cell.clone()))
        }
    }

    /// `std.map.contains(m, k)` → bool.
    fn builtin_map_contains(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        let map_key = MapKey(args[1].clone());
        Ok(Value::Bool(cell.data.contains_key(&map_key)))
    }

    /// `std.map.keys(m)` → [K] (declaration order).
    fn builtin_map_keys(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        Ok(Value::Arr(cell.order.clone().into_boxed_slice()))
    }

    /// `std.map.values(m)` → [V] (declaration order).
    fn builtin_map_values(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        let mut values = Vec::with_capacity(cell.order.len());
        for (_, v) in map_ordered_entries(cell) {
            values.push(v.clone());
        }
        Ok(Value::Arr(values.into_boxed_slice()))
    }

    /// `std.map.entries(m)` → [(K, V)] in insertion order (D17).
    fn builtin_map_entries(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        let mut entries = Vec::with_capacity(cell.order.len());
        for (k, v) in map_ordered_entries(cell) {
            entries.push(Value::Tuple(Box::new([k.clone(), v.clone()])));
        }
        Ok(Value::Arr(entries.into_boxed_slice()))
    }

    /// `std.map.len(m)` → int.
    fn builtin_map_len(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        Ok(Value::Int(cell.data.len() as i64))
    }

    /// `std.map.clone(m)` → fresh map (deep copy).
    fn builtin_map_clone(&self, args: &[Value]) -> Result<Value, RuntimeErrorKind> {
        map_cell_arg!(self, args, binding, cell);
        Ok(Value::Map(cell.clone()))
    }

    /// The out-of-bounds runtime error for `std.arr.set`, matching the raw
    /// `a[i]` message of the `ArrSet*` instructions (0.0.3 V03).
    fn arr_index_error(&self, index: i64, len: usize) -> RuntimeErrorKind {
        RuntimeErrorKind::IndexOutOfRange { index, len }
    }

    /// The defensive rejection for `EnumIs` / `EnumPayload` (0.0.6 T07
    /// review): one constructor so the three refusal paths cannot drift.
    fn enum_payload_mismatch(variant_ref: u16) -> RuntimeErrorKind {
        RuntimeErrorKind::EnumPayloadMismatch { variant_ref }
    }

    pub(crate) fn step(&mut self) -> Result<(), RuntimeErrorKind> {
        let frame = *self.frames.last().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let func = &self.module.functions[frame.func.0 as usize];
        let code = &func.code;
        if frame.ip >= code.len() {
            return Err(RuntimeErrorKind::BadJumpTarget);
        }
        let op = code[frame.ip];
        let opcode = Opcode::from_byte(op).ok_or(RuntimeErrorKind::InvalidOpcode(op))?;
        let mut ip = frame.ip + 1;

        // Read an operand of `n` bytes; defensive length checks.
        macro_rules! take {
            ($n:expr) => {{
                let n: usize = $n;
                if ip + n > code.len() {
                    return Err(RuntimeErrorKind::BadJumpTarget);
                }
                let s = &code[ip..ip + n];
                ip += n;
                s
            }};
        }
        // Like `take!` but does not advance `ip` (jumps overwrite it).
        macro_rules! take_untracked {
            ($n:expr) => {{
                let n: usize = $n;
                if ip + n > code.len() {
                    return Err(RuntimeErrorKind::BadJumpTarget);
                }
                &code[ip..ip + n]
            }};
        }
        match opcode {
            Opcode::Const => {
                let s = take!(4);
                let id = u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize;
                let v = match self.module.constants.get(id) {
                    Some(Const::Int(v)) => Value::Int(*v),
                    Some(Const::Float(v)) => Value::Float(*v),
                    Some(Const::Str(s)) => Value::Str(Box::from(s.as_ref())),
                    None => {
                        return Err(RuntimeErrorKind::ConstOutOfRange(
                            fleen_compiler::codegen::ConstId(id as u32),
                        ));
                    }
                };
                self.stack.push(v);
            }
            Opcode::True => self.stack.push(Value::Bool(true)),
            Opcode::False => self.stack.push(Value::Bool(false)),
            Opcode::Unit => self.stack.push(Value::Unit),
            Opcode::Pop => {
                self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
            }
            Opcode::Dup => {
                let v = self
                    .stack
                    .last()
                    .cloned()
                    .ok_or(RuntimeErrorKind::StackUnderflow)?;
                // 0.0.8 T08 backstop: `Dup` copies a Copy-typed value, and a
                // captured function value copies its capture list with it
                // (D11). A Future/channel/ptr *capture* would alias on that
                // copy — the same silent-alias rule the container backstops
                // enforce — so refuse the copy here too. The LoadLocal
                // posture applies unchanged: a top-level Channel handle
                // stays legal (an Rc bump is the intended handle semantics),
                // while a top-level Future/Ptr can only reach `Dup` through
                // malformed bytecode (both are non-Copy, so legal codegen
                // emits `DupDeep` and the ptr guard fires first).
                reject_deep_fork(&v)?;
                self.stack.push(v);
            }
            Opcode::LoadLocal => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let idx = frame.stack_base + slot;
                // 0.0.5 T06: `AddrOf` may have promoted this slot to a stable
                // heap cell (`Value::Cell`); the load dereferences it so
                // reads before and after promotion are unchanged.
                let v = self.read_slot(idx)?;
                // 0.0.4 T08 defensive backstop: a plain load clones the
                // `Value`, which for a Future deep-copies the whole suspended
                // frame — a fork. Typeck/ownership reject every bare read of
                // a Future local, so reaching this needs malformed bytecode.
                // A top-level Channel load stays legal: the clone is an Rc
                // bump, the intended handle-load semantics — but a channel
                // *buried* in a container (`Ok(...)`, an array) is a silent
                // alias; typeck rejects the bare read of such a local, and
                // the deep walk mirrors it (0.0.4 review fix).
                reject_deep_fork(&v)?;
                self.stack.push(v);
            }
            Opcode::StoreLocal => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let idx = frame.stack_base + slot;
                if idx >= self.stack.len() {
                    return Err(RuntimeErrorKind::StackShape);
                }
                // 0.0.5 T06: write through a promoted slot's stable cell.
                write_slot(&mut self.stack[idx], v);
            }
            Opcode::LoadGlobal => {
                let s = take!(2);
                let id = u16::from_le_bytes([s[0], s[1]]) as usize;
                // 0.0.5 T06: dereference a promoted global's stable cell.
                let v = self.read_global(id)?;
                // 0.0.4 review-fix backstop, matching `LoadLocal`: a global
                // load clones the `Value`, which for a Future deep-copies the
                // suspended frame. Typeck rejects Future globals outright
                // (`FutureNotStorable`), so this is malformed-bytecode-only;
                // the deep walk also covers a container of either kind.
                reject_deep_fork(&v)?;
                self.stack.push(v);
            }
            Opcode::StoreGlobal => {
                let s = take!(2);
                let id = u16::from_le_bytes([s[0], s[1]]) as usize;
                let g = self
                    .module
                    .globals
                    .get(id)
                    .ok_or(RuntimeErrorKind::GlobalOutOfRange(
                        fleen_compiler::codegen::GlobalId(id as u32),
                    ))?;
                if !g.mutable && !self.current_frame_is_init() {
                    return Err(RuntimeErrorKind::ImmutableGlobal(
                        fleen_compiler::codegen::GlobalId(id as u32),
                    ));
                }
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                // 0.0.5 T06: write through a promoted global's stable cell.
                write_slot(&mut self.globals[id], v);
            }
            Opcode::IAdd => self.int_binop(|a, b| a.checked_add(*b))?,
            Opcode::ISub => self.int_binop(|a, b| a.checked_sub(*b))?,
            Opcode::IMul => self.int_binop(|a, b| a.checked_mul(*b))?,
            Opcode::IDiv => {
                let (a, b) = self.pop_int_pair()?;
                if b == 0 {
                    return Err(RuntimeErrorKind::DivisionByZero);
                }
                let v = a
                    .checked_div(b)
                    .ok_or(RuntimeErrorKind::ArithmeticOverflow)?;
                self.stack.push(Value::Int(v));
            }
            Opcode::IMod => {
                let (a, b) = self.pop_int_pair()?;
                if b == 0 {
                    return Err(RuntimeErrorKind::DivisionByZero);
                }
                let v = a
                    .checked_rem(b)
                    .ok_or(RuntimeErrorKind::ArithmeticOverflow)?;
                self.stack.push(Value::Int(v));
            }
            Opcode::FAdd => self.float_binop(|a, b| a + b)?,
            Opcode::FSub => self.float_binop(|a, b| a - b)?,
            Opcode::FMul => self.float_binop(|a, b| a * b)?,
            Opcode::FDiv => self.float_binop(|a, b| a / b)?,
            Opcode::Eq => self.eq_op(|eq| eq)?,
            Opcode::Ne => self.eq_op(|eq| !eq)?,
            Opcode::Lt => self.ord_op(|o| o == std::cmp::Ordering::Less)?,
            Opcode::Gt => self.ord_op(|o| o == std::cmp::Ordering::Greater)?,
            Opcode::Le => self.ord_op(|o| o != std::cmp::Ordering::Greater)?,
            Opcode::Ge => self.ord_op(|o| o != std::cmp::Ordering::Less)?,
            Opcode::Not => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match v {
                    Value::Bool(b) => self.stack.push(Value::Bool(!b)),
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                }
            }
            Opcode::NegI => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match v {
                    Value::Int(i) => self.stack.push(Value::Int(
                        i.checked_neg()
                            .ok_or(RuntimeErrorKind::ArithmeticOverflow)?,
                    )),
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                }
            }
            Opcode::NegF => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match v {
                    Value::Float(x) => self.stack.push(Value::Float(-x)),
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                }
            }
            Opcode::Jump => {
                let s = take_untracked!(2);
                let target = u16::from_le_bytes([s[0], s[1]]) as usize;
                ip = self.checked_target(frame.func, target)?;
            }
            Opcode::JumpIfFalse => {
                let s = take_untracked!(2);
                let target = u16::from_le_bytes([s[0], s[1]]) as usize;
                match self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Bool(false) => ip = self.checked_target(frame.func, target)?,
                    Value::Bool(true) => ip += 2,
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                }
            }
            Opcode::JumpIfTrue => {
                let s = take_untracked!(2);
                let target = u16::from_le_bytes([s[0], s[1]]) as usize;
                match self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Bool(true) => ip = self.checked_target(frame.func, target)?,
                    Value::Bool(false) => ip += 2,
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                }
            }
            Opcode::Call => {
                let s = take!(2);
                let id = u16::from_le_bytes([s[0], s[1]]) as u32;
                let fid = FuncId(id);
                // Peek arg count from the callee.
                let params = self
                    .module
                    .functions
                    .get(id as usize)
                    .ok_or(RuntimeErrorKind::FuncOutOfRange(fid))?
                    .params;
                let start = frame.ip;
                self.frames
                    .last_mut()
                    .ok_or(RuntimeErrorKind::StackUnderflow)?
                    .ip = ip;
                if let Err(e) = self.call(fid, params) {
                    // `call` fails before the callee's frame is pushed, so
                    // the top frame is still the caller: rewind its ip to
                    // the `Call` itself or `locate_error` would report the
                    // next instruction's span.
                    self.frames
                        .last_mut()
                        .ok_or(RuntimeErrorKind::StackUnderflow)?
                        .ip = start;
                    return Err(e);
                }
                return Ok(());
            }
            Opcode::LoadFunc => {
                let s = take!(2);
                let id = u16::from_le_bytes([s[0], s[1]]) as u32;
                if id as usize >= self.module.functions.len() {
                    return Err(RuntimeErrorKind::FuncOutOfRange(FuncId(id)));
                }
                self.stack.push(Value::Func {
                    id: FuncId(id),
                    // LoadFunc always produces a *bare* function value; the
                    // capture list only fills via PartialApply (T08).
                    captures: Vec::new().into(),
                });
            }
            Opcode::CallValue => {
                let s = take!(1);
                let argc = s[0] as u16;
                if self.stack.len() < argc as usize + 1 {
                    return Err(RuntimeErrorKind::StackUnderflow);
                }
                let idx = self.stack.len() - argc as usize - 1;
                let f = self.stack.remove(idx);
                match f {
                    Value::Func { id: fid, captures } => {
                        // D15: the callee's parameter slots are the capture
                        // list followed by the stack arguments, so the call
                        // must consume `captures.len() + argc` values in
                        // total and that total must equal `params`. A bare
                        // function value (empty captures) behaves exactly
                        // like the pre-T08 path.
                        let mut args: Vec<Value> = (0..argc)
                            .map(|_| self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow))
                            .collect::<Result<Vec<_>, _>>()?;
                        args.reverse();
                        // Guard the u16 cast before it truncates: a forged
                        // capture list could overflow `argc`'s width.
                        let total = u16::try_from(captures.len() + argc as usize)
                            .map_err(|_| RuntimeErrorKind::StackShape)?;
                        for c in captures {
                            self.stack.push(c);
                        }
                        for a in args {
                            self.stack.push(a);
                        }
                        let start = frame.ip;
                        self.frames
                            .last_mut()
                            .ok_or(RuntimeErrorKind::StackUnderflow)?
                            .ip = ip;
                        if let Err(e) = self.call(fid, total) {
                            // Same rewind as the `Call` arm: `call` errors
                            // surface before the callee's frame is pushed.
                            self.frames
                                .last_mut()
                                .ok_or(RuntimeErrorKind::StackUnderflow)?
                                .ip = start;
                            return Err(e);
                        }
                        return Ok(());
                    }
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                }
            }
            Opcode::Return => {
                let ret = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let done = self.frames.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                self.stack.truncate(done.stack_base);
                // Move the return value back onto the caller's stack. Under
                // exclusive ownership (`Str`/`Boxed`/`Ok`/`Err` are not
                // reference counted) cloning here would deep-copy every
                // returned value; the module result is read by `run` from
                // the stack after the last frame unwinds.
                self.stack.push(ret);
                return Ok(());
            }
            Opcode::BindMatch => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let v = self
                    .stack
                    .last()
                    .cloned()
                    .ok_or(RuntimeErrorKind::StackUnderflow)?;
                // The cloned scrutinee is normally the product of the
                // choose-lowering `Dup` (which already ran its fork-kind
                // backstop), so this is a forged-bytecode backstop only —
                // a captured-func value with a buried Channel re-cloned
                // here would alias the buffer before the bind.
                reject_deep_fork(&v)?;
                let idx = frame.stack_base + slot;
                if idx >= self.stack.len() {
                    return Err(RuntimeErrorKind::StackShape);
                }
                // 0.0.5 T06: a matched local may be a promoted slot.
                write_slot(&mut self.stack[idx], v);
            }
            // 0.0.2 U13: scalar → string. Typeck guarantees the operand is a
            // scalar; a non-scalar reaching here is a compiler bug, so this is
            // a hard error rather than a silent fallback.
            Opcode::ToStr => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let s = fmt_scalar(&v).ok_or(RuntimeErrorKind::CastOperandNotScalar)?;
                self.stack.push(Value::Str(s.as_str().into()));
            }
            // ----------------------------------------------------------------
            // 0.0.2 U09: ownership & Result instructions (BYTECODE.md §5.9–5.11).
            // Type/shape violations below are defensive — `fleen-verify`
            // rejects malformed modules before execution — and fail loudly
            // rather than falling through as a no-op, which would corrupt
            // every depth invariant the verifier reasons about.
            // ----------------------------------------------------------------
            Opcode::AllocBox => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                // Runtime backstop for hand-written bytecode (typeck forbids
                // boxing a borrow handle — Ref never inside Boxed, so this
                // is unreachable from compiled code; `fleen-verify` has no
                // value-type view of the stack, so release builds need the
                // check too, not just a debug_assert).
                if matches!(v, Value::Ref { .. }) {
                    return Err(RuntimeErrorKind::BorrowOutOfRange);
                }
                self.stack.push(Value::Boxed(Box::new(v)));
            }
            Opcode::DerefBox => {
                // `b → b v`: the box stays on the stack (peek, not pop); a
                // copy of the pointee is pushed. The operand may be a borrow
                // handle (`ref box<T>` read path) — resolve it first.
                let copy = {
                    let b = self.stack.last().ok_or(RuntimeErrorKind::StackUnderflow)?;
                    match self.read_ref(b)?.as_value() {
                        Value::Boxed(inner) => inner.as_ref().clone(),
                        _ => return Err(RuntimeErrorKind::StackShape),
                    }
                };
                // A box read copies the pointee out — the same copy-out
                // posture as `GetField`/`EnumPayload`: a pointee (or captured
                // function value pointee) holding a fork-kind value would
                // alias on this copy, so refuse it. `box<T>` holds owned
                // types and `Func` is Copy, so `box p` over a partial is
                // source-reachable, not just forged-bytecode territory.
                reject_deep_fork_unconditional(&copy)?;
                self.stack.push(copy);
            }
            Opcode::StoreDerefBox => {
                // `b v →`: replace the pointee, old value released by the
                // assignment's Drop. Through a borrow handle the write lands
                // in the handle's target slot (the only form with persistent
                // effect; the compiler's own lowering no longer emits this
                // opcode — see `fleen-compiler/src/lower` AssignDeref).
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let b = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match b {
                    Value::Boxed(mut inner) => {
                        *inner = v;
                    }
                    Value::Ref { .. } => {
                        let idx = self
                            .ref_index(&b)
                            .ok_or(RuntimeErrorKind::BorrowOutOfRange)?;
                        let slot = self
                            .stack
                            .get_mut(idx)
                            .ok_or(RuntimeErrorKind::BorrowOutOfRange)?;
                        match slot {
                            Value::Boxed(inner) => **inner = v,
                            _ => return Err(RuntimeErrorKind::StackShape),
                        }
                    }
                    _ => return Err(RuntimeErrorKind::StackShape),
                }
            }
            Opcode::MakeRefLocal => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]);
                let idx = frame.stack_base + slot as usize;
                let existing = self.stack.get(idx).ok_or(RuntimeErrorKind::StackShape)?;
                let handle = match existing {
                    // Forwarding: the slot already holds a handle (a `ref`
                    // parameter re-passed to another `ref` parameter). Push
                    // the original handle as-is — re-wrapping would create a
                    // handle-to-handle, which dereference cannot see through.
                    // The check is on the *slot contents*, not the stack top:
                    // with several ref arguments in one call the top of the
                    // stack is the previously prepared argument.
                    Value::Ref { .. } => existing.clone(),
                    _ => Value::Ref {
                        base: frame.stack_base as u32,
                        slot,
                    },
                };
                self.stack.push(handle);
            }
            Opcode::DupDeep => {
                // `clone`'s stack form: deep copy the top. `Box<Value>`'s
                // derived Clone copies recursively; a handle on top copies
                // the value it points at, never the handle.
                let copy = {
                    let top = self.stack.last().ok_or(RuntimeErrorKind::StackUnderflow)?;
                    self.read_ref(top)?.as_value().clone()
                };
                // Fork-kind values are non-Copy, so compiled code never
                // emits `clone` for one (and never for a `Func`, which is
                // Copy and routes to `Dup`) — but this *is* a deep copy of
                // whatever reaches it, so the guard costs one walk and
                // closes the forged-bytecode hole (a captured-func value
                // with a buried Channel would otherwise alias here).
                reject_deep_fork(&copy)?;
                self.stack.push(copy);
            }
            Opcode::MoveLocal => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let idx = frame.stack_base + slot;
                // Consumptive read: the slot is cleared so the moved value's
                // Drop cannot be deferred to frame destruction.
                let v = {
                    let slot_v = self
                        .stack
                        .get_mut(idx)
                        .ok_or(RuntimeErrorKind::StackShape)?;
                    // 0.0.5 T06: a promoted slot moves its pointee out (the
                    // cell stays as the slot marker, now holding Unit — the
                    // unsafe author's referent-validity contract is theirs).
                    match slot_v {
                        Value::Cell(cell) => {
                            std::mem::replace(&mut *cell.borrow_mut(), Value::Unit)
                        }
                        other => std::mem::replace(other, Value::Unit),
                    }
                };
                self.stack.push(v);
            }
            Opcode::CloneLocal => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let idx = frame.stack_base + slot;
                // 0.0.4 T08 defensive backstop: a Future clone forks the
                // suspended frame; a Channel clone is an alias without
                // `split`. Typeck rejects both source forms, so this only
                // fires for malformed bytecode; the deep walk covers the
                // same kinds inside `Ok`/`Err`/array containers (0.0.4
                // review fix).
                let resolved = self.read_slot(idx)?;
                reject_deep_fork_unconditional(&resolved)?;
                match resolved {
                    v @ Value::Ref { .. } => {
                        let copy = self.read_ref(&v)?.as_value().clone();
                        self.stack.push(copy);
                    }
                    other => self.stack.push(other),
                }
            }
            Opcode::CloneGlobal => {
                let s = take!(2);
                let id = u16::from_le_bytes([s[0], s[1]]) as usize;
                // 0.0.4 T08 defensive backstop: globals may not hold a Future
                // (the read would fork the frame) or a Channel (the read
                // would alias the buffer without `split`) — typeck rejects
                // both global types, so this only fires for malformed
                // bytecode; the deep walk covers the same kinds inside
                // `Ok`/`Err`/array containers (0.0.4 review fix).
                // 0.0.5 T06: dereference a promoted global's stable cell.
                let g = self.read_global(id)?;
                reject_deep_fork_unconditional(&g)?;
                // Globals never hold borrow handles in compiled code (typeck
                // forbids storing a `Ref`); the defensive backstop for
                // hand-written modules is the dereference at the consumption
                // point, not the copy here.
                self.stack.push(g);
            }
            Opcode::PackOk => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                // Same runtime backstop as `AllocBox` (Ref never inside Ok).
                if matches!(v, Value::Ref { .. }) {
                    return Err(RuntimeErrorKind::BorrowOutOfRange);
                }
                self.stack.push(Value::Ok(Box::new(v)));
            }
            Opcode::PackErr => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                // Same runtime backstop as `AllocBox` (Ref never inside Err).
                if matches!(v, Value::Ref { .. }) {
                    return Err(RuntimeErrorKind::BorrowOutOfRange);
                }
                self.stack.push(Value::Err(Box::new(v)));
            }
            Opcode::IsErr => {
                // Pops the *duplicated* copy the `?`/choose-Result lowering
                // puts on top; the original Result stays for the matching
                // Unwrap on either branch.
                let r = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let is_err = match r {
                    Value::Ok(_) => false,
                    Value::Err(_) => true,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                self.stack.push(Value::Bool(is_err));
            }
            Opcode::UnwrapOk => {
                let r = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match r {
                    Value::Ok(v) => self.stack.push(*v),
                    Value::Err(_) => return Err(RuntimeErrorKind::ResultMismatch),
                    _ => return Err(RuntimeErrorKind::StackShape),
                }
            }
            Opcode::UnwrapErr => {
                let r = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match r {
                    Value::Err(e) => self.stack.push(*e),
                    Value::Ok(_) => return Err(RuntimeErrorKind::ResultMismatch),
                    _ => return Err(RuntimeErrorKind::StackShape),
                }
            }
            // ----------------------------------------------------------------
            // 0.0.3 V02: struct instructions (bytecode v3, 0xB0–0xB3).
            // Shape violations are defensive — `fleen-verify` rejects
            // malformed modules before execution.
            // ----------------------------------------------------------------
            Opcode::StructNew => {
                let s = take!(2);
                let id = u16::from_le_bytes([s[0], s[1]]) as usize;
                let n = self
                    .module
                    .struct_defs
                    .get(id)
                    .ok_or(RuntimeErrorKind::StructOutOfRange(id as u16))?
                    .field_types
                    .len();
                if self.stack.len() < n {
                    return Err(RuntimeErrorKind::StackUnderflow);
                }
                let fields: Vec<Value> = self.stack.split_off(self.stack.len() - n);
                self.stack.push(Value::Struct(fields.into_boxed_slice()));
            }
            Opcode::GetField => {
                let s = take!(2);
                let offset = u16::from_le_bytes([s[0], s[1]]) as usize;
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                // The object may be a borrow handle (`ref S` parameter read
                // path) — dereference first; the copy-out semantics make the
                // read trivially safe (D2).
                let copy = {
                    let resolved = self.read_ref(&v)?;
                    match resolved.as_value() {
                        Value::Struct(fields) => {
                            if offset >= fields.len() {
                                return Err(RuntimeErrorKind::FieldOutOfRange {
                                    index: offset as u16,
                                    len: fields.len(),
                                });
                            }
                            fields[offset].clone()
                        }
                        _ => return Err(RuntimeErrorKind::StackShape),
                    }
                };
                // 0.0.8 T08 backstop, mirroring `ArrGet`: a field read
                // copies out, and a captured function value field would
                // alias its Future/channel/ptr captures on that copy.
                reject_deep_fork_unconditional(&copy)?;
                self.stack.push(copy);
            }
            Opcode::SetFieldLocal => {
                let s = take!(4);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let offset = u16::from_le_bytes([s[2], s[3]]) as usize;
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let idx = frame.stack_base + slot;
                let slot_v = self
                    .stack
                    .get_mut(idx)
                    .ok_or(RuntimeErrorKind::StackShape)?;
                // Field writes go through local/global struct bindings only
                // (typeck rejects writes through borrow handles), so a `Ref`
                // in the slot is malformed bytecode. 0.0.5 T06: a promoted
                // slot is dereferenced so the write lands in the cell.
                with_slot_mut(slot_v, |inner| match inner {
                    Value::Struct(fields) => {
                        if offset >= fields.len() {
                            return Err(RuntimeErrorKind::FieldOutOfRange {
                                index: offset as u16,
                                len: fields.len(),
                            });
                        }
                        // The overwrite drops the old field value.
                        fields[offset] = v;
                        Ok(())
                    }
                    _ => Err(RuntimeErrorKind::StackShape),
                })?;
            }
            Opcode::SetFieldGlobal => {
                let s = take!(4);
                let gid = u16::from_le_bytes([s[0], s[1]]) as usize;
                let offset = u16::from_le_bytes([s[2], s[3]]) as usize;
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                if gid >= self.globals.len() {
                    return Err(RuntimeErrorKind::GlobalOutOfRange(
                        fleen_compiler::codegen::GlobalId(gid as u32),
                    ));
                }
                // Writing a field does not rebind the global, so the
                // `mutable` gate of `StoreGlobal` does not apply here (same
                // rule as `deref b = v` on a const box binding).
                with_slot_mut(&mut self.globals[gid], |inner| match inner {
                    Value::Struct(fields) => {
                        if offset >= fields.len() {
                            return Err(RuntimeErrorKind::FieldOutOfRange {
                                index: offset as u16,
                                len: fields.len(),
                            });
                        }
                        fields[offset] = v;
                        Ok(())
                    }
                    _ => Err(RuntimeErrorKind::StackShape),
                })?;
            }
            // ----------------------------------------------------------------
            // 0.0.3 V03: array instructions (bytecode v3, 0xB4–0xB8).
            // `ArrGet` bounds failures are NOT defensive — the `a[i]` syntax
            // is bounds-checked at runtime by design (D3). Other shape
            // violations are defensive (fleen-verify rejects malformed
            // modules before execution).
            // ----------------------------------------------------------------
            Opcode::ArrNew => {
                let s = take!(2);
                let n = u16::from_le_bytes([s[0], s[1]]) as usize;
                let elems = self.take_n_values(n)?;
                self.stack.push(Value::Arr(elems));
            }
            // 0.1.0 A-T11: tuple opcodes (bytecode v10, 0xA7–0xAA).
            // `TupleNew` pops the n elements and pushes the tuple; source
            // order is element order (the literal lowers with element 0
            // deepest), so the `ArrNew` split_off shape applies verbatim.
            // verify checked `n ≥ 2` and the stack depth; the defensive
            // underflow check stays (the forged-bytecode route).
            Opcode::TupleNew => {
                let s = take!(2);
                let n = u16::from_le_bytes([s[0], s[1]]) as usize;
                let elems = self.take_n_values(n)?;
                self.stack.push(Value::Tuple(elems));
            }
            // `TupleGet` (§5.22): pops the runtime index and the tuple,
            // pushes element `index`. The index is a stack value (the A-T10
            // as-built — one byte, no operand), so the `0 ≤ i < n` range
            // check is here, not in verify (D6-style: not defensive — this
            // is the documented runtime behavior of `t.i`).
            Opcode::TupleGet => {
                let i = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let t = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let idx = match i {
                    Value::Int(i) => i,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                let Value::Tuple(elems) = t else {
                    return Err(RuntimeErrorKind::StackShape);
                };
                if idx < 0 || idx as usize >= elems.len() {
                    return Err(RuntimeErrorKind::TupleIndexOutOfRange {
                        index: idx,
                        len: elems.len(),
                    });
                }
                // A read is a copy-out: Copy elements copy naturally, owned
                // elements deep-copy through the slot clone (the array/
                // struct field-read posture). The tuple stays intact —
                // `t.i` never moves out of `t`.
                self.stack.push(elems[idx as usize].clone());
            }
            // `TupleIs` (§5.23): the identity slot — the tuple comes back
            // unchanged. Validation only: a non-tuple underneath is
            // malformed (StackShape), mirroring `EnumIs`'s payload-mismatch
            // backstop.
            Opcode::TupleIs => {
                let t = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                if !matches!(t, Value::Tuple(_)) {
                    return Err(RuntimeErrorKind::StackShape);
                }
                self.stack.push(t);
            }
            // `TuplePayload` (§5.23): the pattern-attempt form — pops the
            // tuple and pushes element `index` (the compile-time u16 the
            // pattern lowering derived). An out-of-range index is malformed
            // bytecode (StackShape, the EnumPayload posture), not the
            // runtime range error.
            Opcode::TuplePayload => {
                let s = take!(2);
                let index = u16::from_le_bytes([s[0], s[1]]) as usize;
                let t = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let Value::Tuple(elems) = t else {
                    return Err(RuntimeErrorKind::StackShape);
                };
                if index >= elems.len() {
                    return Err(RuntimeErrorKind::StackShape);
                }
                self.stack.push(elems[index].clone());
            }
            // 0.0.11 T05: map literal construction (bytecode 0xAF, v9).
            // Map keys are restricted to int/bool/string by typeck (D5), so the
            // interior-mutability-bearing `Value` variants can never be keys.
            #[allow(clippy::mutable_key_type)]
            Opcode::NewMap => {
                let s = take!(2);
                let n = u16::from_le_bytes([s[0], s[1]]) as usize;
                if self.stack.len() < 2 * n {
                    return Err(RuntimeErrorKind::StackUnderflow);
                }
                let pairs = self.stack.split_off(self.stack.len() - 2 * n);
                let mut order = Vec::with_capacity(n);
                let mut data: std::collections::HashMap<MapKey, Value> =
                    std::collections::HashMap::new();
                // Clippy's `chunks_exact_to_as_chunks` suggests `as_chunks::<2>()`,
                // but that returns `(&[[Value; 2]], &[Value])` which is not
                // directly iterable — keep `chunks_exact` with explicit indexing.
                #[allow(clippy::chunks_exact_to_as_chunks)]
                for pair in pairs.chunks_exact(2) {
                    map_upsert_entry(&mut order, &mut data, pair[0].clone(), pair[1].clone());
                }
                self.stack
                    .push(Value::Map(Box::new(MapCell { order, data })));
            }
            // 0.1.0 B-T05/B-T06: map write (0xA6; §5.20). Pop `v` (top),
            // then `k`, then `m`; upsert into `m` and push the map back.
            // `m k v → m`.
            #[allow(clippy::mutable_key_type)]
            Opcode::MapSet => {
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let k = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let m = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let cell = match m {
                    Value::Map(cell) => cell,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                let MapCell {
                    mut order,
                    mut data,
                } = *cell;
                map_upsert_entry(&mut order, &mut data, k, v);
                self.stack
                    .push(Value::Map(Box::new(MapCell { order, data })));
            }
            // 0.1.0 board B review: the global in-place upsert (0xAB; §5.20).
            // Pop `v`, then `k`, and upsert into the map held by global
            // `gid` — the copy-and-store-back of the local path would need a
            // `LoadGlobal` deep copy and a `StoreGlobal`, which verify rejects
            // on a `const` global. Writing into the map does not rebind the
            // global, so the `mutable` gate does not apply (the
            // `ArrSetGlobal` rule).
            #[allow(clippy::mutable_key_type)]
            Opcode::MapSetGlobal => {
                let s = take!(2);
                let gid = u16::from_le_bytes([s[0], s[1]]) as usize;
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let k = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                if gid >= self.globals.len() {
                    return Err(RuntimeErrorKind::GlobalOutOfRange(
                        fleen_compiler::codegen::GlobalId(gid as u32),
                    ));
                }
                with_slot_mut(&mut self.globals[gid], |inner| match inner {
                    Value::Map(cell) => {
                        map_upsert_entry(&mut cell.order, &mut cell.data, k, v);
                        Ok(())
                    }
                    _ => Err(RuntimeErrorKind::StackShape),
                })?;
            }
            Opcode::ArrLen => {
                // `a → a int`: peek — the array stays on the stack. Through
                // a borrow handle (`ref [T]` read path) the target's length
                // is read.
                let len = {
                    let a = self.stack.last().ok_or(RuntimeErrorKind::StackUnderflow)?;
                    match self.read_ref(a)?.as_value() {
                        Value::Arr(elems) => elems.len(),
                        _ => return Err(RuntimeErrorKind::StackShape),
                    }
                };
                self.stack.push(Value::Int(len as i64));
            }
            Opcode::ArrGet => {
                // `a i → v` (pop form, the V02 `GetField` erratum shape):
                // the element copy is a deep copy for owned element types,
                // so the read never disturbs the original. The sign check
                // comes before the range check — `a[-1]` must be an
                // out-of-range error, never a huge usize index.
                //
                // For a map base (`Value::Map`), the key is popped first,
                // then the map; the result is `Result[V, string]` —
                // `Ok(value)` if found, `Err("key not found")` if not.
                let key = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let base = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                // One lookup body shared by the bare-map and chained-result
                // arms (0.0.11 review fix): the deep-fork backstop and the
                // D3 missing-key Err cannot drift between them.
                let map_lookup = |cell: &MapCell, key: Value| -> Result<Value, RuntimeErrorKind> {
                    let map_key = MapKey(key);
                    match cell.data.get(&map_key) {
                        Some(v) => {
                            // Same defensive backstop as the array arm
                            // above: the value read is a deep copy, which
                            // would fork a suspended Future frame or alias
                            // a channel buffer. Typeck seals a map's value
                            // slot (D6), so this only fires for malformed
                            // bytecode.
                            reject_deep_fork_unconditional(v)?;
                            Ok(Value::Ok(Box::new(v.clone())))
                        }
                        None => Ok(Value::Err(Box::new(Value::Str("key not found".into())))),
                    }
                };
                let copy = {
                    let resolved = self.read_ref(&base)?;
                    match resolved.as_value() {
                        Value::Arr(elems) => {
                            let i = match key {
                                Value::Int(i) => i,
                                _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                            };
                            if i < 0 || i as usize >= elems.len() {
                                return Err(RuntimeErrorKind::IndexOutOfRange {
                                    index: i,
                                    len: elems.len(),
                                });
                            }
                            // 0.0.4 T08 defensive backstop: the element copy
                            // would fork a suspended Future frame or alias a
                            // channel buffer. Typeck rejects arrays that
                            // hold either as element type, so this only fires
                            // for malformed bytecode; the deep walk covers
                            // the same kinds inside `Ok`/`Err`/nested-array
                            // containers (0.0.4 review fix).
                            reject_deep_fork_unconditional(&elems[i as usize])?;
                            elems[i as usize].clone()
                        }
                        Value::Map(cell) => map_lookup(cell, key)?,
                        // 0.0.11 D4 (review fix): `m[k][k2]` — the outer
                        // base is the `Result` a previous `m[k]` read
                        // produced. An `Ok` payload that is a map is looked
                        // up exactly like a bare map; a bare `Err` (the
                        // inner read missed) propagates unchanged — there
                        // is no key to look up.
                        Value::Ok(inner) => match &**inner {
                            Value::Map(cell) => map_lookup(cell, key)?,
                            _ => return Err(RuntimeErrorKind::StackShape),
                        },
                        v @ Value::Err(_) => v.clone(),
                        _ => return Err(RuntimeErrorKind::StackShape),
                    }
                };
                self.stack.push(copy);
            }
            Opcode::ArrSetLocal => {
                let s = take!(2);
                let slot = u16::from_le_bytes([s[0], s[1]]) as usize;
                let i = match self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Int(i) => i,
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                };
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let idx = frame.stack_base + slot;
                let slot_v = self
                    .stack
                    .get_mut(idx)
                    .ok_or(RuntimeErrorKind::StackShape)?;
                // Element writes go through local/global array bindings
                // only (typeck rejects writes through borrow handles), so a
                // `Ref` in the slot is malformed bytecode. 0.0.5 T06: a
                // promoted slot is dereferenced so the write lands in the
                // cell.
                with_slot_mut(slot_v, |inner| match inner {
                    Value::Arr(elems) => {
                        if i < 0 || i as usize >= elems.len() {
                            return Err(RuntimeErrorKind::IndexOutOfRange {
                                index: i,
                                len: elems.len(),
                            });
                        }
                        // The overwrite drops the old element value.
                        elems[i as usize] = v;
                        Ok(())
                    }
                    _ => Err(RuntimeErrorKind::StackShape),
                })?;
            }
            Opcode::ArrSetGlobal => {
                let s = take!(2);
                let gid = u16::from_le_bytes([s[0], s[1]]) as usize;
                let i = match self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Int(i) => i,
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                };
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                if gid >= self.globals.len() {
                    return Err(RuntimeErrorKind::GlobalOutOfRange(
                        fleen_compiler::codegen::GlobalId(gid as u32),
                    ));
                }
                // Writing an element does not rebind the global, so the
                // `mutable` gate of `StoreGlobal` does not apply here (same
                // rule as `SetFieldGlobal` on a const struct binding).
                with_slot_mut(&mut self.globals[gid], |inner| match inner {
                    Value::Arr(elems) => {
                        if i < 0 || i as usize >= elems.len() {
                            return Err(RuntimeErrorKind::IndexOutOfRange {
                                index: i,
                                len: elems.len(),
                            });
                        }
                        elems[i as usize] = v;
                        Ok(())
                    }
                    _ => Err(RuntimeErrorKind::StackShape),
                })?;
            }
            // ----------------------------------------------------------------
            // 0.0.3 V04: range instructions (bytecode v3, 0xB9–0xBB).
            // A Range is a plain pair of ints; `RangeStart`/`RangeEnd` read a
            // bound once, before the `for` loop, and leave the Range on the
            // stack for the `Pop` the desugar emits. Not reachable from
            // source until V06 (`std.collection.range`), so a non-Range
            // operand here is malformed bytecode.
            // ----------------------------------------------------------------
            Opcode::MakeRange => {
                // `start end → r`.
                let end = match self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Int(v) => v,
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                };
                let start = match self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Int(v) => v,
                    _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
                };
                self.stack.push(Value::Range { start, end });
            }
            Opcode::RangeStart => {
                // `r → r int`: peek, the Range stays on the stack.
                let r = match self.stack.last().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Range { start, .. } => *start,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                self.stack.push(Value::Int(r));
            }
            Opcode::RangeEnd => {
                let r = match self.stack.last().ok_or(RuntimeErrorKind::StackUnderflow)? {
                    Value::Range { end, .. } => *end,
                    _ => return Err(RuntimeErrorKind::StackShape),
                };
                self.stack.push(Value::Int(r));
            }
            // 0.0.4 T05: async / await (bytecode v4, 0xC0–0xC3). These
            // operate on the coroutine frame machinery in `frame.rs`
            // (T04): `AsyncStart` produces a not-yet-started Future and
            // returns it to the caller; `Poll`/`Await` drive a Future to
            // completion (`resume_frame` + the body's own `Return` delivers
            // the payload). `Suspend` is the yield boundary that the T06
            // executor and T07 channels wire; it is unreachable from 0.0.4
            // T05 lowering (there is no suspension source), so reaching it
            // here is a malformed/unsupported program, reported defensively.
            Opcode::AsyncStart => {
                // `AsyncStart` is the head of an `async func` body. Called
                // via a normal `Call`, it packages the frame's parameter
                // slots into a not-yet-started coroutine frame (T04 `D1`:
                // `resume_pc = ip`, i.e. the body entry right after this
                // instruction) and returns that `Future` value to the
                // caller. It must be a leaf (frame-last) instruction: the
                // body that follows is driven later by `Poll`/`Await`.
                let frame = *self.frames.last().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let params = self.module.functions[frame.func.0 as usize].params as usize;
                let locals = self.func_locals(frame.func)?;
                let args: Vec<Value> = (0..params)
                    .map(|i| {
                        self.stack
                            .get(frame.stack_base + i)
                            .cloned()
                            .ok_or(RuntimeErrorKind::StackShape)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let mut slots = args;
                slots.resize(locals, Value::Unit);
                let future = FutureFrame {
                    func: frame.func,
                    resume_pc: ip, // body entry = the instruction after AsyncStart
                    locals: slots,
                    operands: Vec::new(),
                    state: FutureState::Resumable,
                    // Not a spawned task yet; `std.async.run` assigns the id
                    // when (and if) it turns this frame into a root task.
                    task_id: 0,
                };
                // Unwind this call like `Return` (deliver the Future to the
                // caller). No callee frame may be live above an `AsyncStart`.
                let done = self.frames.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                self.stack.truncate(done.stack_base);
                self.stack.push(Value::Future(Box::new(future)));
                return Ok(());
            }
            Opcode::Suspend => {
                // Cooperative yield boundary (0.0.4 T06): detach the running
                // task's whole suspended-frame chain from the shared stack and
                // hand it to `run_inner`, which parks it in the scheduler and
                // runs the next task. Unlike T05's defensive error, this is now
                // the real suspension path reached by `yield_now`/`sleep`/and,
                // from T07, channel send/recv. The chain is moved (never copied)
                // and resumes at `ip` (the instruction after this one) via
                // `resume_chain`.
                // Capture the current frame's identity BEFORE suspend_chain pops it.
                let suspend_frame = self.frames.last().copied();
                // T16 (D8, wasm playground): `std.io.sleep` returns immediately.
                // The compiler still emits a trailing `Suspend` in async bodies;
                // consume the wasm sentinel before detaching so sleep becomes a
                // no-op instead of an extra cooperative yield.
                if let Some(frame) = suspend_frame
                    && let Some((func_id, suspend_ip, deadline)) = self.sleep_deadline
                {
                    let cur_fid = frame.func.0 as usize;
                    let cur_ip = frame.ip;
                    if func_id == cur_fid && suspend_ip == cur_ip && deadline == i64::MIN {
                        self.sleep_deadline = None;
                        return Ok(());
                    }
                }
                let chain = self.suspend_chain(ip)?;
                // Consume a sleep deadline only if it was recorded for this
                // exact suspension point (function + ip). A stale deadline from a
                // sync helper's `sleep` (which emits no Suspend) must not leak.
                let ready_at_ms = if let Some(frame) = suspend_frame {
                    if let Some((func_id, suspend_ip, deadline)) = self.sleep_deadline {
                        // The frame's ip points to the Suspend instruction (it's
                        // advanced at the end of `step`). The deadline was recorded
                        // with this same ip at the `sleep` builtin (where the caller's
                        // ip had already been advanced to the Suspend by the Call).
                        let cur_fid = frame.func.0 as usize;
                        let cur_ip = frame.ip;
                        if func_id == cur_fid && suspend_ip == cur_ip {
                            self.sleep_deadline = None;
                            Some(deadline)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    self.sleep_deadline = None;
                    None
                };
                self.pending = Some(Task { chain, ready_at_ms });
                return Ok(());
            }
            Opcode::Poll | Opcode::Await => {
                // Drive a `Future` to completion. Pop the Future, then advance
                // *this* (the awaiting) frame's ip past the instruction so the
                // resumed body — which `resume_frame` pushes above it — hands
                // control back to the instruction after `Await` once its own
                // `Return` unwinds. `Call` does the same advance before pushing
                // a callee frame (the U09 ip-rewind lesson). On failure the
                // advance is rolled back: `step()` only writes `frame.ip` on
                // the success path (the `locate_error` invariant), so a failed
                // resume reports the `Await` itself, not the next instruction.
                let fut = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let Value::Future(f) = fut else {
                    return Err(RuntimeErrorKind::FutureExpected);
                };
                let await_pc = self
                    .frames
                    .last()
                    .ok_or(RuntimeErrorKind::StackUnderflow)?
                    .ip;
                self.frames
                    .last_mut()
                    .ok_or(RuntimeErrorKind::StackUnderflow)?
                    .ip = ip;
                // `resume_frame` validates before pushing, so on failure no
                // callee frame was installed and the awaiting frame is still
                // the innermost one.
                if let Err(kind) = self.resume_frame(*f) {
                    if let Some(awaiting) = self.frames.last_mut() {
                        awaiting.ip = await_pc;
                    }
                    return Err(kind);
                }
                return Ok(());
            }
            // 0.0.4 T07: channel operations (0xC4–0xC7).
            Opcode::ChannelNew => {
                // Stack: cap -> ch
                let cap = self.pop_int()?;
                if cap < 0 {
                    return Err(RuntimeErrorKind::InvalidChannelCapacity);
                }
                let inner = Rc::new(RefCell::new(ChannelInner {
                    cap: cap as usize,
                    buffer: std::collections::VecDeque::new(),
                    senders: std::collections::VecDeque::new(),
                    receivers: std::collections::VecDeque::new(),
                    payload_kind: None,
                    closed: false,
                    payload_is_unit: false,
                }));
                self.stack.push(Value::Channel(inner));
            }
            Opcode::ChannelSend => {
                // Stack: ch v -> (unit). `true` = the task parked on this
                // send (its chain is in the channel's sender queue, so the
                // frame no longer exists and the ip tail must not run);
                // `false` = completed, fall through to advance the ip.
                if self.do_channel_send(ip)? {
                    return Ok(());
                }
            }
            Opcode::ChannelRecv => {
                // Stack: ch -> v (may suspend; same contract as send).
                if self.do_channel_recv(ip)? {
                    return Ok(());
                }
            }
            Opcode::ChannelSplit => {
                // Stack: ch -> ch2
                let inner = self.pop_channel_handle()?;
                // Split returns a second handle to the same inner buffer.
                self.stack.push(Value::Channel(inner));
            }
            // 0.0.5 T05/T06: pointer opcodes. `AddrOf` promotes the referent
            // slot to a stable heap cell (promote-on-addr, PLAN §4); the
            // local/global access paths dereference the cell transparently.
            Opcode::AddrOf => {
                let s = take!(2);
                let place = u16::from_le_bytes([s[0], s[1]]);
                // Bit 15 of the place operand: clear = local slot, set =
                // global id (T05 encoding).
                let cell = if place & 0x8000 != 0 {
                    let gid = (place & 0x7FFF) as usize;
                    if gid >= self.globals.len() {
                        return Err(RuntimeErrorKind::GlobalOutOfRange(
                            fleen_compiler::codegen::GlobalId(gid as u32),
                        ));
                    }
                    promote_slot(&mut self.globals[gid])
                } else {
                    let slot = (place & 0x7FFF) as usize;
                    let idx = frame.stack_base + slot;
                    let slot_v = self
                        .stack
                        .get_mut(idx)
                        .ok_or(RuntimeErrorKind::StackShape)?;
                    promote_slot(slot_v)
                };
                self.stack.push(Value::Ptr(cell));
            }
            Opcode::LoadPtr => {
                // `ptr → v`: pop the handle, push a copy of the pointee.
                let p = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let cell = match p {
                    Value::Ptr(cell) => cell,
                    _ => return Err(RuntimeErrorKind::PtrExpected),
                };
                let v = cell.borrow().clone();
                self.stack.push(v);
            }
            Opcode::StorePtr => {
                // `v ptr →`: pop the handle (top), then the pointee value,
                // and write it through the cell.
                let p = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let cell = match p {
                    Value::Ptr(cell) => cell,
                    _ => return Err(RuntimeErrorKind::PtrExpected),
                };
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                *cell.borrow_mut() = v;
            }
            Opcode::EnumNew => {
                let s = take!(4);
                let enum_id = u16::from_le_bytes([s[0], s[1]]);
                let variant_idx = u16::from_le_bytes([s[2], s[3]]);
                let def = self
                    .module
                    .enum_defs
                    .get(enum_id as usize)
                    .ok_or(RuntimeErrorKind::EnumIndexOutOfRange(enum_id))?;
                let variant = def.variants.get(variant_idx as usize).ok_or(
                    RuntimeErrorKind::EnumVariantOutOfRange {
                        enum_id,
                        variant: variant_idx,
                    },
                )?;
                let n = variant.payload_types.len();
                // Pop payload values in reverse.
                let mut payload = Vec::with_capacity(n);
                for _ in 0..n {
                    payload.push(self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?);
                }
                payload.reverse();
                self.stack.push(Value::Enum {
                    variant: variant_idx,
                    payload: payload.into_boxed_slice(),
                });
            }
            Opcode::EnumIs => {
                let s = take!(2);
                let target = u16::from_le_bytes([s[0], s[1]]);
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let matches = match v {
                    Value::Enum { variant, .. } => variant == target,
                    _ => return Err(Self::enum_payload_mismatch(target)),
                };
                self.stack.push(Value::Bool(matches));
            }
            Opcode::EnumPayload => {
                let s = take!(4);
                let variant_ref = u16::from_le_bytes([s[0], s[1]]);
                let index = u16::from_le_bytes([s[2], s[3]]) as usize;
                let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                let (variant, payload) = match v {
                    Value::Enum { variant, payload } => (variant, payload),
                    _ => return Err(Self::enum_payload_mismatch(variant_ref)),
                };
                if variant != variant_ref {
                    return Err(Self::enum_payload_mismatch(variant_ref));
                }
                let p = payload
                    .get(index)
                    .ok_or(Self::enum_payload_mismatch(variant_ref))?
                    .clone();
                // 0.0.8 T08 backstop, mirroring `ArrGet`: the payload read
                // copies out, and a captured function value payload would
                // alias its Future/channel/ptr captures on that copy.
                reject_deep_fork_unconditional(&p)?;
                self.stack.push(p);
            }
            // 0.0.8 T08: `PartialApply k` (0xCE) pops the k most recent
            // stack values plus the function value beneath them and pushes
            // the function with those k arguments *appended* to its capture
            // list (D13 stack shape `f a₁…aₖ → f'`). A bare function value
            // gets its first captures; applying an already-captured value
            // extends the list, so chains read in source order. The VM is
            // flag-blind (D15): this is unconditional, exactly like `Call`.
            Opcode::PartialApply => {
                let s = take!(1);
                let k = s[0] as usize;
                if self.stack.len() < k + 1 {
                    return Err(RuntimeErrorKind::StackUnderflow);
                }
                let mut args: Vec<Value> = (0..k)
                    .map(|_| self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow))
                    .collect::<Result<Vec<_>, _>>()?;
                args.reverse();
                let f = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
                match f {
                    Value::Func { id, captures } => {
                        // A capture list is a new storage location (D9: the
                        // capture list joins the `PtrNotStorable` ban list),
                        // and re-applying an already-captured value *clones*
                        // the existing list — a Future/Channel/Ptr capture
                        // would fork or alias right here, before any copy
                        // path ever sees the value. Guard the args (the
                        // values being captured) and the existing list (the
                        // re-apply clone) identically.
                        for a in &args {
                            reject_deep_fork_unconditional(a)?;
                        }
                        for c in &captures {
                            reject_deep_fork_unconditional(c)?;
                        }
                        // `captures` is owned here (matched out of the popped
                        // value), so move out of it instead of re-cloning —
                        // chained applies stay O(1) per apply, not O(n²).
                        let mut merged = captures.into_vec();
                        merged.append(&mut args);
                        self.stack.push(Value::Func {
                            id,
                            captures: merged.into_boxed_slice(),
                        });
                    }
                    // Defensive: verify rejects PartialApply under a
                    // non-function, and typeck never emits one.
                    _ => return Err(RuntimeErrorKind::StackShape),
                }
            }
            // 0.1.0 board D: `ChanClose` (0xCF, D-T08) and `Select` (0xD0,
            // D-T08). Both leave their result on the stack and fall through
            // to advance `ip` past the instruction; a parking `Select`
            // returns early (its chain was detached with `frame.ip` still at
            // the `Select` itself for re-poll on wake).
            Opcode::ChanClose => {
                let s = take!(1);
                let payload_is_unit = s[0] != 0;
                self.do_chan_close(payload_is_unit)?;
            }
            Opcode::Select => {
                let n = {
                    let s = take!(2);
                    u16::from_le_bytes([s[0], s[1]]) as usize
                };
                let has_otherwise = take!(1)[0] != 0;
                if self.do_select(n, has_otherwise, frame.ip)? {
                    return Ok(());
                }
            }
        }
        self.frames
            .last_mut()
            .ok_or(RuntimeErrorKind::StackUnderflow)?
            .ip = ip;
        Ok(())
    }

    fn checked_target(&self, fid: FuncId, target: usize) -> Result<usize, RuntimeErrorKind> {
        let code = &self.module.functions[fid.0 as usize].code;
        if target > code.len() {
            return Err(RuntimeErrorKind::BadJumpTarget);
        }
        Ok(target)
    }

    fn pop_int_pair(&mut self) -> Result<(i64, i64), RuntimeErrorKind> {
        let b = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let a = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        match (a, b) {
            (Value::Int(x), Value::Int(y)) => Ok((x, y)),
            _ => Err(RuntimeErrorKind::ArithTypeMismatch),
        }
    }

    fn pop_int(&mut self) -> Result<i64, RuntimeErrorKind> {
        let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        match v {
            Value::Int(n) => Ok(n),
            _ => Err(RuntimeErrorKind::ArithTypeMismatch),
        }
    }

    /// 0.0.4 T07: `channel.send(value)` — may suspend when no receiver is
    /// waiting and (for a buffered channel) the buffer is full.
    ///
    /// The send expression has type `unit`, so on every completion path a
    /// `Value::Unit` is left on the stack (the statement wrapper pops it).
    /// Returns `Ok(true)` when the task parked: its whole frame chain was
    /// detached into the channel's sender queue with the `Unit` already on
    /// top, and the op is *complete* on resume — the frame resumes at the
    /// instruction after `ChannelSend`. `Ok(false)` means the value was
    /// accepted (handed to a parked receiver or buffered) and the sender
    /// continues in place.
    fn do_channel_send(&mut self, ip: usize) -> Result<bool, RuntimeErrorKind> {
        let value = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let inner = self.pop_channel_handle()?;
        let mut ch = inner.borrow_mut();

        // D36 §2: close rejects only sends attempted after the flag was set;
        // senders already parked in `ch.senders` stay deliverable.
        if ch.closed {
            return Err(RuntimeErrorKind::SendOnClosedChannel);
        }

        // 0.0.4 review-fix backstop: a borrow handle never crosses a channel
        // (D4). A `Value::Ref` stores an absolute operand-stack index that
        // cannot survive a suspension snapshot — typeck rejects the send
        // (`ChannelPayloadBorrowed`), so reaching this is malformed bytecode.
        if matches!(value, Value::Ref { .. }) {
            return Err(RuntimeErrorKind::ChannelPayloadBorrowed);
        }

        // 0.0.4 T08 defensive backstop: the first accepted payload fixes the
        // channel's runtime kind and every later send must match it. Typeck
        // owns the static uniformity rule, so a mismatch here is malformed
        // bytecode — better reported at the send than surfacing delayed and
        // mislocated at the receiver's next typed instruction. `Ok`/`Err`
        // collapse to one `Result` kind (see `Value::payload_kind`).
        let kind = value.payload_kind();
        match ch.payload_kind {
            Some(recorded) if recorded != kind => {
                return Err(RuntimeErrorKind::ChannelPayloadMismatch {
                    recorded,
                    found: kind,
                });
            }
            Some(_) => {}
            None => ch.payload_kind = Some(kind),
        }

        // A parked receiver is waiting: hand the value over directly (the
        // buffer is necessarily empty — a receiver only parks then) and wake
        // it. The receiver's chain resumes *after* its `recv` instruction,
        // so the payload is injected into its innermost frame's operands.
        if let Some(receiver_chain) = ch.receivers.pop_front() {
            let chain = Self::inject_value_into_chain(receiver_chain, value);
            self.scheduler.push_ready(crate::executor::Task {
                chain,
                ready_at_ms: None,
            });
            self.stack.push(Value::Unit);
            return Ok(false);
        }

        // Buffered channel with room: park the value in the buffer (FIFO).
        if ch.cap > 0 && ch.buffer.len() < ch.cap {
            ch.buffer.push_back(value);
            self.stack.push(Value::Unit);
            return Ok(false);
        }

        // Rendezvous with no receiver, or full buffer: park the sender. The
        // payload moves into the queue together with the chain; the `Unit`
        // result stays on the (detached) operand stack so the resumed frame
        // continues as if the send had just completed.
        self.stack.push(Value::Unit);
        let chain = self.park_on_channel(ip)?;
        self.remember_channel_waiter(&inner);
        ch.senders.push_back((value, chain));
        Ok(true)
    }

    /// Pop a channel handle off the operand stack (0.0.4 T07). T08: a
    /// non-channel operand is `ChannelExpected` (mirroring `FutureExpected`)
    /// — defensive only, since typeck produces `ChannelSend`/`ChannelRecv`/
    /// `ChannelSplit` only under a `channel<T>` receiver, and the shared
    /// `ChannelInner` root is what all three operate on.
    fn pop_channel_handle(&mut self) -> Result<Rc<RefCell<ChannelInner>>, RuntimeErrorKind> {
        let v = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        match v {
            Value::Channel(inner) => Ok(inner),
            _ => Err(RuntimeErrorKind::ChannelExpected),
        }
    }

    /// Root a channel that just gained a parked task (T07): one handle per
    /// `ChannelInner`, deduplicated by pointer so repeated park/unpark cycles
    /// on the same channel do not grow the registry.
    fn remember_channel_waiter(&mut self, inner: &Rc<RefCell<ChannelInner>>) {
        if !self
            .channel_waiters
            .iter()
            .any(|v| matches!(v, Value::Channel(existing) if Rc::ptr_eq(existing, inner)))
        {
            self.channel_waiters.push(Value::Channel(Rc::clone(inner)));
        }
    }

    /// Detach the running task's frame chain for a channel park, guarding the
    /// synchronous cases (0.0.4 T07b): a `send`/`recv` that must block is only
    /// executable inside a task — the innermost frame must be future-marked.
    /// In a *synchronous* caller (no future frame anywhere) nothing else can
    /// ever run to satisfy the op — that is the T07b deadlock, raised here
    /// directly. A sync helper called *from* an async body parks fine: it
    /// inherits `is_future`, so `suspend_chain` captures the whole live chain
    /// below the task boundary (its mid-execution `CallFrame` snapshots
    /// soundly — locals and operands are moved out wholesale).
    fn park_on_channel(&mut self, ip: usize) -> Result<Vec<FutureFrame>, RuntimeErrorKind> {
        if !self.frames.last().is_some_and(|f| f.is_future) {
            if self.frames.iter().any(|f| f.is_future) {
                return Err(RuntimeErrorKind::StackShape);
            }
            return Err(RuntimeErrorKind::ChannelDeadlock);
        }
        self.suspended_on_channel = true;
        self.suspend_chain(ip)
    }

    /// Inject a value into the innermost frame's operands of a suspended chain.
    /// Used for the channel wake paths: the receiver's frame was suspended
    /// *after* its `recv` instruction with the channel handle popped, so the
    /// payload goes on top of its operands and the frame resumes holding it.
    fn inject_value_into_chain(mut chain: Vec<FutureFrame>, value: Value) -> Vec<FutureFrame> {
        if let Some(innermost) = chain.last_mut() {
            innermost.operands.push(value);
        }
        chain
    }

    /// 0.0.4 T07: `channel.recv()` — may suspend when no sender is waiting
    /// and the buffer is empty.
    ///
    /// Returns `Ok(true)` when the task parked (its chain is in the channel's
    /// receiver queue; the waker injects the payload — see
    /// [`Self::inject_value_into_chain`]). `Ok(false)` means a value was
    /// produced and pushed; the receiver continues in place.
    fn do_channel_recv(&mut self, ip: usize) -> Result<bool, RuntimeErrorKind> {
        let inner = self.pop_channel_handle()?;
        let mut ch = inner.borrow_mut();

        // Buffered value available: take it (FIFO). If a sender is parked the
        // buffer was full — its payload now fits into the freed slot.
        if ch.cap > 0
            && let Some(value) = ch.buffer.pop_front()
        {
            self.stack.push(value);
            if let Some((parked_value, sender_chain)) = ch.senders.pop_front() {
                ch.buffer.push_back(parked_value);
                self.scheduler.push_ready(crate::executor::Task {
                    chain: sender_chain,
                    ready_at_ms: None,
                });
            }
            return Ok(false);
        }

        // No buffered value (rendezvous, or an emptied buffer): take a parked
        // sender's payload and wake it — its send is already complete.
        if let Some((value, sender_chain)) = ch.senders.pop_front() {
            self.stack.push(value);
            self.scheduler.push_ready(crate::executor::Task {
                chain: sender_chain,
                ready_at_ms: None,
            });
            return Ok(false);
        }

        // Closed and drained (buffer and pre-close parked senders both
        // exhausted above): `unit` EOF on a unit channel, mismatch backstop
        // on a non-unit channel (D36 §1). Checked *after* residual draining
        // so close never discards already-accepted payloads.
        if ch.closed {
            if ch.payload_is_unit {
                self.stack.push(Value::Unit);
                return Ok(false);
            }
            return Err(RuntimeErrorKind::RecvOnClosedChannelTypeMismatch);
        }

        // Nothing to receive: park the receiver. On wake a sender injects the
        // payload into the innermost frame's operands (the resume is *after*
        // this instruction, with the channel handle already popped).
        let chain = self.park_on_channel(ip)?;
        self.remember_channel_waiter(&inner);
        ch.receivers.push_back(chain);
        Ok(true)
    }

    /// 0.1.0 D-T08: `ChanClose` — mark the shared `ChannelInner` closed
    /// (idempotent; every `split` handle aliases it) and record the static
    /// `payload_is_unit` verdict (D36 §1/§2). Pops `ch`, pushes `unit`.
    ///
    /// Parked receivers are woken now: a closed channel is recv-ready, and
    /// leaving them queued would strand them into a false `ChannelDeadlock`.
    /// On a `channel<unit>` each wakes with `Value::Unit` injected after its
    /// `ChannelRecv`; on a non-unit channel a receiver parked before close
    /// raises `RecvOnClosedChannelTypeMismatch` *at close* (D36 §1) — close
    /// aborts and `release_channel_waiters` drops the still-queued chains.
    fn do_chan_close(&mut self, payload_is_unit: bool) -> Result<(), RuntimeErrorKind> {
        let inner = self.pop_channel_handle()?;
        {
            let mut ch = inner.borrow_mut();
            ch.closed = true;
            ch.payload_is_unit = payload_is_unit;
            if !payload_is_unit && !ch.receivers.is_empty() {
                return Err(RuntimeErrorKind::RecvOnClosedChannelTypeMismatch);
            }
            while let Some(receiver_chain) = ch.receivers.pop_front() {
                let chain = Self::inject_value_into_chain(receiver_chain, Value::Unit);
                self.scheduler.push_ready(Task {
                    chain,
                    ready_at_ms: None,
                });
            }
        }
        // Select waiters watching this channel see `closed` on the next
        // scheduling boundary (`wake_ready_select_waiters`); no immediate
        // scan is needed here because a running task never yields to the
        // scheduler until it suspends or returns.
        self.stack.push(Value::Unit);
        Ok(())
    }

    /// 0.1.0 D-T08: `Select` — poll `n` channel handles on top of the stack
    /// (arm 0 deepest) for **recv-readiness** (buffer non-empty, parked
    /// sender, or closed; a parked receiver is not readiness). First ready
    /// arm in declaration order wins; pushes its `0`-based `int` tag.
    ///
    /// On no-ready: `has_otherwise` pops the handles and pushes `-1` (the tag
    /// dispatch then enters `otherwise`); without `otherwise` the task parks
    /// in `select_waiters` and resumes **at `select_pc`** (this `Select`'s own
    /// `ip`) with the `n` handles still on its operand stack, so wake re-runs
    /// this poll from scratch rather than committing to a channel a peer may
    /// already have drained (D31). Returns `Ok(true)` when parked.
    fn do_select(
        &mut self,
        n: usize,
        has_otherwise: bool,
        select_pc: usize,
    ) -> Result<bool, RuntimeErrorKind> {
        let stack_len = self.stack.len();
        if n == 0 || stack_len < n {
            return Err(RuntimeErrorKind::StackShape);
        }
        let base = stack_len - n;
        for (tag, v) in self.stack[base..].iter().enumerate() {
            match v {
                Value::Channel(inner) => {
                    if channel_is_recv_ready(&inner.borrow()) {
                        self.stack.truncate(base);
                        self.stack.push(Value::Int(tag as i64));
                        return Ok(false);
                    }
                }
                _ => return Err(RuntimeErrorKind::ChannelExpected),
            }
        }
        if has_otherwise {
            self.stack.truncate(base);
            self.stack.push(Value::Int(-1));
            return Ok(false);
        }

        // Handles stay on the operand stack: `suspend_chain` moves them into
        // the innermost frame's `operands`, and `resume_frame` puts them back
        // in place before `resume_pc = select_pc` re-executes `Select`.
        // Only clone the `Rc` handles on the parking branch.
        let handles = self.stack[base..]
            .iter()
            .map(|v| match v {
                Value::Channel(inner) => Rc::clone(inner),
                _ => unreachable!("select operands were checked above"),
            })
            .collect();
        let chain = self.park_on_channel(select_pc)?;
        self.select_waiters.push(SelectWaiter {
            channels: handles,
            chain,
        });
        Ok(true)
    }

    /// Move every parked `Select` waiter that has gained at least one
    /// recv-ready arm channel into the scheduler's ready queue (D36 §4).
    /// Waking does not choose the arm — the resumed task re-executes `Select`
    /// and polls in declaration order, so a racing consumer that drained the
    /// channel first simply causes a re-park, never a lost payload.
    fn wake_ready_select_waiters(&mut self) {
        let mut i = 0;
        while i < self.select_waiters.len() {
            let ready = self.select_waiters[i]
                .channels
                .iter()
                .any(|inner| channel_is_recv_ready(&inner.borrow()));
            if ready {
                let waiter = self.select_waiters.remove(i);
                self.scheduler.push_ready(Task {
                    chain: waiter.chain,
                    ready_at_ms: None,
                });
            } else {
                i += 1;
            }
        }
    }

    fn int_binop(&mut self, f: impl Fn(&i64, &i64) -> Option<i64>) -> Result<(), RuntimeErrorKind> {
        let (a, b) = self.pop_int_pair()?;
        let v = f(&a, &b).ok_or(RuntimeErrorKind::ArithmeticOverflow)?;
        self.stack.push(Value::Int(v));
        Ok(())
    }

    fn float_binop(&mut self, f: fn(f64, f64) -> f64) -> Result<(), RuntimeErrorKind> {
        let b = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let a = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        match (a, b) {
            (Value::Float(x), Value::Float(y)) => {
                self.stack.push(Value::Float(f(x, y)));
                Ok(())
            }
            _ => Err(RuntimeErrorKind::ArithTypeMismatch),
        }
    }

    /// Clone a local slot's current value, transparently through a promoted
    /// stable cell (0.0.5 T06). The cell's pointee is the value `AddrOf`
    /// took a pointer to; reads before and after promotion are unchanged.
    fn read_slot(&self, idx: usize) -> Result<Value, RuntimeErrorKind> {
        match self.stack.get(idx).ok_or(RuntimeErrorKind::StackShape)? {
            Value::Cell(cell) => Ok(cell.borrow().clone()),
            // Every other variant — including `Value::Map` (0.0.11 T05, D2:
            // a map is a move-only owned type; the compiler emits `ArrGet`
            // for `m[k]` when `m` is a `ref` parameter, but `StoreLocal` /
            // `CloneLocal` can also find a map on the stack) — is
            // deep-copied by the derived `Clone` (the `MapCell` + `HashMap`
            // are both `Clone`), so the catch-all below hands back an owned
            // copy. This is the 0.0.2 D3 rule: an element read is a deep
            // copy. Only `Cell` needs the special arm: cloning a `Cell`
            // handle would alias the RefCell instead of copying its value.
            v => Ok(v.clone()),
        }
    }

    /// Clone a global's current value, transparently through a promoted
    /// stable cell (0.0.5 T06) — same rule as `Self::read_slot`.
    fn read_global(&self, id: usize) -> Result<Value, RuntimeErrorKind> {
        match self
            .globals
            .get(id)
            .ok_or(RuntimeErrorKind::GlobalOutOfRange(
                fleen_compiler::codegen::GlobalId(id as u32),
            ))? {
            Value::Cell(cell) => Ok(cell.borrow().clone()),
            v => Ok(v.clone()),
        }
    }

    /// Absolute operand-stack index a borrow handle points at, or `None`
    /// for any other value (0.0.2 U09).
    fn ref_index(&self, v: &Value) -> Option<usize> {
        match v {
            Value::Ref { base, slot } => {
                let idx = *base as usize + *slot as usize;
                (idx < self.stack.len()).then_some(idx)
            }
            _ => None,
        }
    }

    /// Read-only dereference: a handle yields the slot it points at, any
    /// other value yields itself (TICKETS U09).
    ///
    /// Handles use absolute stack indices, so the target is found even after
    /// operand-stack reallocation. Typeck guarantees a handle only points at
    /// a frame below the current call chain (which therefore outlives it);
    /// the range check here is the defensive backstop for hand-written
    /// bytecode, firing [`RuntimeErrorKind::BorrowOutOfRange`].
    fn read_ref<'s>(&'s self, v: &'s Value) -> Result<Resolved<'s>, RuntimeErrorKind> {
        match self.ref_index(v) {
            Some(idx) => {
                let target = &self.stack[idx];
                // Handle-to-handle cannot arise from the compiler: the only
                // handle producer, `MakeRefLocal`, forwards an existing
                // handle instead of re-wrapping one.
                debug_assert!(
                    !matches!(target, Value::Ref { .. }),
                    "handle-to-handle: MakeRefLocal forwarding must prevent re-wrapping"
                );
                // 0.0.5 T06: a `ref` handle may point at an addr-promoted
                // slot (`Value::Cell`). `RefCell` cannot hand out a borrowed
                // reference to its inner value, so the pointee is cloned into
                // an owned `Resolved` in that (rare) case; the common slot
                // stays a zero-copy borrow.
                Ok(match target {
                    Value::Cell(cell) => Resolved::Owned(cell.borrow().clone()),
                    other => Resolved::Borrowed(other),
                })
            }
            None if matches!(v, Value::Ref { .. }) => Err(RuntimeErrorKind::BorrowOutOfRange),
            None => Ok(Resolved::Borrowed(v)),
        }
    }

    fn eq_op(&mut self, f: fn(bool) -> bool) -> Result<(), RuntimeErrorKind> {
        let b = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let a = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        // Borrow handles dereference before comparing (BYTECODE.md §3.2);
        // the derived structural `PartialEq` on `Ref` is for tests only.
        let a = self.read_ref(&a)?;
        let b = self.read_ref(&b)?;
        let eq = match (a.as_value(), b.as_value()) {
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Float(x), Value::Float(y)) => x == y,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Str(x), Value::Str(y)) => x == y,
            (Value::Unit, Value::Unit) => true,
            // Function values compare by target identity, as pre-T08. The
            // capture list stays out of the comparison on purpose: capture
            // *value* equality is unspecified semantics T08 never asked for
            // (a structural compare would also have to define equality for
            // Future/channel/ptr captures, which are refused even to
            // inspect). Two values of the same function are simply equal,
            // captured or bare — matching the pre-T08 `Func(x) == Func(y)`
            // identity rule the D14 minimal-surface posture keeps.
            (
                Value::Func {
                    id: ix,
                    captures: _,
                },
                Value::Func {
                    id: iy,
                    captures: _,
                },
            ) => ix == iy,
            // A box observes — and compares — its pointee (§3.2, matching
            // Rust's `Box: PartialEq`).
            (Value::Boxed(x), Value::Boxed(y)) => x == y,
            (Value::Ok(x), Value::Ok(y)) => x == y,
            (Value::Err(x), Value::Err(y)) => x == y,
            (Value::Ok(_), Value::Err(_)) | (Value::Err(_), Value::Ok(_)) => false,
            _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
        };
        self.stack.push(Value::Bool(f(eq)));
        Ok(())
    }

    fn ord_op(&mut self, f: impl Fn(std::cmp::Ordering) -> bool) -> Result<(), RuntimeErrorKind> {
        let b = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        let a = self.stack.pop().ok_or(RuntimeErrorKind::StackUnderflow)?;
        // Same handle discipline as `eq_op` (a `ref string` parameter can
        // reach `<`/`<=`/... through ordinary comparison expressions).
        let a = self.read_ref(&a)?;
        let b = self.read_ref(&b)?;
        let r = match (a.as_value(), b.as_value()) {
            (Value::Int(x), Value::Int(y)) => x.cmp(y),
            (Value::Float(x), Value::Float(y)) => x
                .partial_cmp(y)
                .ok_or(RuntimeErrorKind::ArithTypeMismatch)?,
            (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
            (Value::Str(x), Value::Str(y)) => x.cmp(y),
            _ => return Err(RuntimeErrorKind::ArithTypeMismatch),
        };
        self.stack.push(Value::Bool(f(r)));
        Ok(())
    }

    /// Move the top `n` elements off the operand stack as a boxed slice, for
    /// the container constructors (`ArrNew` / `TupleNew` share one shape: the
    /// elements are already on the stack with element 0 deepest, so source
    /// order is element order). The defensive depth check stays for the
    /// forged-bytecode route — verify already checked `n` and the `min n`
    /// stack effect.
    fn take_n_values(&mut self, n: usize) -> Result<Box<[Value]>, RuntimeErrorKind> {
        if self.stack.len() < n {
            return Err(RuntimeErrorKind::StackUnderflow);
        }
        let elems: Vec<Value> = self.stack.split_off(self.stack.len() - n);
        Ok(elems.into_boxed_slice())
    }
}

/// The result of `Vm::read_ref`: either a zero-copy borrow of a value on
/// the operand stack, or an owned clone of a promoted cell's pointee (which
/// `RefCell` cannot lend a reference to). Consumers read through
/// `Resolved::as_value`.
enum Resolved<'s> {
    Borrowed(&'s Value),
    Owned(Value),
}

impl<'s> Resolved<'s> {
    fn as_value(&self) -> &Value {
        match self {
            Resolved::Borrowed(v) => v,
            Resolved::Owned(v) => v,
        }
    }
}

/// Promote `slot` to a stable heap cell (0.0.5 T06, promote-on-addr) and
/// return a handle to it. Already-promoted slots reuse the existing cell
/// (`AddrOf` is idempotent); the slot's current value moves into the cell.
fn promote_slot(slot: &mut Value) -> Rc<RefCell<Value>> {
    if let Value::Cell(cell) = slot {
        return Rc::clone(cell);
    }
    let old = std::mem::replace(slot, Value::Unit);
    let cell = Rc::new(RefCell::new(old));
    *slot = Value::Cell(Rc::clone(&cell));
    cell
}

/// Run `f` against a local/global slot's underlying value, transparently
/// through a promoted cell (0.0.5 T06). `RefCell` cannot lend `&mut Value`
/// out of a borrow, so the promoted case borrows the cell for the closure's
/// duration instead.
fn with_slot_mut<T>(
    slot: &mut Value,
    f: impl FnOnce(&mut Value) -> Result<T, RuntimeErrorKind>,
) -> Result<T, RuntimeErrorKind> {
    match slot {
        Value::Cell(cell) => f(&mut cell.borrow_mut()),
        _ => f(slot),
    }
}
/// Upsert `k → v` into a map's ordered storage: a present key overwrites in
/// place (its `order` slot is kept), an absent key appends at the tail (the
/// D8 consistency rule — `len` / `keys` / `values` must agree). Shared by the
/// map literal, `std.map.insert`, `MapSet` and `MapSetGlobal`.
#[allow(clippy::mutable_key_type)]
fn map_upsert_entry(
    order: &mut Vec<Value>,
    data: &mut std::collections::HashMap<MapKey, Value>,
    k: Value,
    v: Value,
) {
    let key = MapKey(k.clone());
    if !data.contains_key(&key) {
        order.push(k);
    }
    data.insert(key, v);
}

/// Write `v` into a local/global slot, transparently through a promoted cell
/// (0.0.5 T06). A non-promoted slot stores the value directly.
fn write_slot(slot: &mut Value, v: Value) {
    match slot {
        Value::Cell(cell) => *cell.borrow_mut() = v,
        other => *other = v,
    }
}
