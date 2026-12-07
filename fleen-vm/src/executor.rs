//! Cooperative task executor (0.0.4 T06, F6).
//!
//! Fleen's concurrency is **cooperative and single-threaded**: a task suspends
//! only when a suspension source (a `sleep` timer or `yield_now`, later a
//! channel send/recv in T07) executes inside an async body, and when one task
//! suspends the executor runs the next runnable task. There is no preemption
//! and no shared memory (D3), so a single worker thread is semantically
//! complete for every 0.0.4 feature — the multi-thread worker pool is a later
//! optimization, not a semantic gap.
//!
//! A *task* is a chain of suspended coroutine frames (`Vec<FutureFrame>`, in
//! resume order outermost-first, innermost-last). A root task is a single async
//! body; a task that `await`s a nested future that itself suspends carries more
//! than one suspended frame in its chain. Between tasks the frames are fully
//! detached from the shared operand stack (`suspend_chain` / `resume_chain`),
//! so only one task ever occupies the worker's stack at a time.
//!
//! The scheduler owns runnable tasks and timer-parked tasks. [`Scheduler::next_task`]
//! yields the next runnable task (blocking on a timer deadline when none is
//! runnable), so the `Vm::run` loop can drive tasks to completion in a
//! deterministic round-robin order.

use std::collections::VecDeque;

use crate::frame::FutureFrame;

/// A cooperative task: the suspended-frame chain of one async execution.
///
/// Resume order is outer-most-first — driving `Task::chain` means pushing
/// `chain[0]`, running it (which may itself resume `chain[1]`, … via nested
/// `await`), never jumping out of order. A root task pushed by
/// `std.async.run` has a single element. A task's identity (for nested
/// joins) is its root frame's `FutureFrame::task_id`; the wrapper is rebuilt
/// on every park, but the root frame travels with the chain.
#[derive(Debug)]
pub struct Task {
    /// Suspended coroutine frames, outermost-first, innermost-last.
    pub chain: Vec<FutureFrame>,
    /// A timer deadline, if this task is parked until the clock passes it.
    pub ready_at_ms: Option<i64>,
}

/// Cooperative scheduler over runnable and timer-parked tasks (0.0.4 T06).
#[derive(Debug, Default)]
pub struct Scheduler {
    /// Tasks that can run now, in FIFO order.
    ready: VecDeque<Task>,
    /// Tasks parked until their `ready_at_ms` deadline. Small by design (no
    /// `select`/`join` fan-out in 0.0.4); a linear scan is fine.
    timers: Vec<Task>,
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of tasks the scheduler still owns (ready or parked) — zero means
    /// `std.async.run` has nothing left to join.
    pub fn is_empty(&self) -> bool {
        self.ready.is_empty() && self.timers.is_empty()
    }

    /// Enqueue a task, routing it to the ready queue (no deadline) or the timer
    /// park (has a `ready_at_ms`).
    pub fn enqueue(&mut self, task: Task) {
        if task.ready_at_ms.is_some() {
            self.timers.push(task);
        } else {
            self.ready.push_back(task);
        }
    }

    /// Enqueue a task that can run immediately.
    pub fn push_ready(&mut self, task: Task) {
        self.ready.push_back(task);
    }

    /// Every task the scheduler owns (ready and timer-parked), in no
    /// particular order. Read-only inspection for the T07 channel-deadlock
    /// scan (`Vm::has_blocked_channel_tasks`) — the queues themselves stay
    /// private to the scheduler.
    pub fn iter_tasks(&self) -> impl Iterator<Item = &Task> {
        self.ready.iter().chain(self.timers.iter())
    }

    /// The current monotonic clock in milliseconds. Shares the VM's
    /// process-wide epoch (`Vm::now_mono_ms`): deadlines are computed and
    /// compared on one timebase, so two `OnceLock` start instants can never
    /// skew a timer's wake by a sub-millisecond mismatch.
    fn now_ms(&self) -> i64 {
        super::vm::mono_ms()
    }

    /// Promote every timer task whose deadline has passed onto the ready queue.
    ///
    /// Due timers are promoted in deadline order: a shorter sleep wakes first
    /// even when a scheduling delay made several deadlines pass at once.
    /// `sort_by_key` is stable and `Vec::remove` (not `swap_remove`) keeps the
    /// remaining timers in place, so tasks whose deadlines land on the same
    /// millisecond still wake in the order they went to sleep — the scheduler
    /// stays deterministic for equal deadlines.
    fn promote_timers(&mut self, now_ms: i64) {
        self.timers
            .sort_by_key(|task| task.ready_at_ms.unwrap_or(i64::MAX));
        let mut i = 0;
        while i < self.timers.len() {
            if self.timers[i].ready_at_ms.is_some_and(|d| d <= now_ms) {
                let mut task = self.timers.remove(i);
                task.ready_at_ms = None;
                self.ready.push_back(task);
            } else {
                i += 1;
            }
        }
    }

    /// The earliest pending deadline among timer-parked tasks, if any.
    fn next_deadline(&self) -> Option<i64> {
        self.timers.iter().filter_map(|t| t.ready_at_ms).min()
    }

    /// Return the next runnable task, or `None` if the scheduler is empty.
    ///
    /// Ready tasks always win (the scheduler never blocks on a timer while a
    /// task is runnable — otherwise an early timeout could starve a ready task
    /// that had not yet reached its own sleep). Only when no ready task exists
    /// does it sleep until the earliest pending deadline, promote the now-due
    /// timers, and return one of them.
    pub fn next_task(&mut self) -> Option<Task> {
        self.promote_timers(self.now_ms());
        if let Some(task) = self.ready.pop_front() {
            return Some(task);
        }
        if let Some(deadline) = self.next_deadline() {
            let now = self.now_ms();
            if deadline > now {
                // T16 (D8): wasm32 has no threads/timers; sleep is stubbed to
                // return immediately, so timers should not be parked. Advance
                // logically rather than blocking the worker's event loop.
                #[cfg(not(target_arch = "wasm32"))]
                std::thread::sleep(std::time::Duration::from_millis((deadline - now) as u64));
                #[cfg(target_arch = "wasm32")]
                {
                    self.promote_timers(deadline);
                    return self.ready.pop_front();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.promote_timers(self.now_ms());
            #[cfg(target_arch = "wasm32")]
            self.promote_timers(i64::MAX);
        }
        self.ready.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parked(deadline: i64) -> Task {
        Task {
            chain: Vec::new(),
            ready_at_ms: Some(deadline),
        }
    }

    #[test]
    fn promote_timers_orders_by_deadline_not_insertion_order() {
        let mut scheduler = Scheduler::new();
        for deadline in [30, 10, 20] {
            scheduler.enqueue(parked(deadline));
        }
        // Nothing is due yet; the pass still puts the timers in deadline order,
        // so a delayed wake promotes 10 before 30 instead of insertion order.
        scheduler.promote_timers(0);
        let order: Vec<i64> = scheduler
            .timers
            .iter()
            .map(|task| task.ready_at_ms.expect("parked"))
            .collect();
        assert_eq!(order, vec![10, 20, 30]);
    }

    #[test]
    fn promote_timers_moves_every_due_task_to_ready() {
        let mut scheduler = Scheduler::new();
        for deadline in [30, 10, 20] {
            scheduler.enqueue(parked(deadline));
        }
        scheduler.promote_timers(100);
        assert!(scheduler.timers.is_empty());
        assert_eq!(scheduler.ready.len(), 3);
        assert!(
            scheduler
                .ready
                .iter()
                .all(|task| task.ready_at_ms.is_none())
        );
    }
}
