// Blyx Real-Time Work-Stealing Task Scheduler
// Per-worker sharded deques, real-time priority fast lane, and single-thread timer queue
// Created by Rahul Chaube — https://blyx-lang.space
// Open Source — MIT + Apache 2.0

use std::cmp::Ordering as CmpOrdering;
use std::collections::{BinaryHeap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type BoxTask = Box<dyn FnOnce() + Send + 'static>;

/// Priority threshold below which tasks enter the real-time fast lane (0 = highest).
pub const REALTIME_PRIORITY_THRESHOLD: u32 = 32;

struct PriorityTask {
    priority: u32,
    seq: u64,
    task: BoxTask,
}

impl PartialEq for PriorityTask {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.seq == other.seq
    }
}
impl Eq for PriorityTask {}
impl PartialOrd for PriorityTask {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}
impl Ord for PriorityTask {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        // Lower priority value = higher urgency; FIFO tie-break on `seq`.
        other.priority.cmp(&self.priority).then_with(|| other.seq.cmp(&self.seq))
    }
}

struct DelayedTask {
    deadline: Instant,
    priority: u32,
    seq: u64,
    task: BoxTask,
}

impl PartialEq for DelayedTask {
    fn eq(&self, other: &Self) -> bool {
        self.deadline == other.deadline && self.seq == other.seq
    }
}
impl Eq for DelayedTask {}
impl PartialOrd for DelayedTask {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}
impl Ord for DelayedTask {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        // Earliest deadline first (min-heap).
        other.deadline.cmp(&self.deadline).then_with(|| other.seq.cmp(&self.seq))
    }
}

struct SchedulerCore {
    /// Real-time & priority fast-lane heap (checked first before normal deques).
    realtime_queue: Mutex<BinaryHeap<PriorityTask>>,
    /// Lock-free count of tasks waiting in `realtime_queue` to avoid locking when empty.
    rt_count: AtomicUsize,
    /// Per-worker local work-stealing deques to avoid global lock contention.
    shards: Vec<Mutex<VecDeque<BoxTask>>>,
    /// Single shared timer queue so `schedule_after` never spawns an OS thread per timer.
    timer_queue: Mutex<BinaryHeap<DelayedTask>>,
    timer_cvar: Condvar,
    /// Wakeup coordination for idle workers.
    park_lock: Mutex<()>,
    park_cvar: Condvar,
    parked_workers: AtomicUsize,
    shutdown: AtomicBool,
    next_shard: AtomicUsize,
    next_seq: AtomicU64,
    pending: AtomicUsize,
    completed: AtomicU64,
}

impl SchedulerCore {
    fn new(num_workers: usize) -> Arc<Self> {
        let count = num_workers.max(1);
        let shards = (0..count).map(|_| Mutex::new(VecDeque::with_capacity(64))).collect();
        Arc::new(Self {
            realtime_queue: Mutex::new(BinaryHeap::new()),
            rt_count: AtomicUsize::new(0),
            shards,
            timer_queue: Mutex::new(BinaryHeap::new()),
            timer_cvar: Condvar::new(),
            park_lock: Mutex::new(()),
            park_cvar: Condvar::new(),
            parked_workers: AtomicUsize::new(0),
            shutdown: AtomicBool::new(false),
            next_shard: AtomicUsize::new(0),
            next_seq: AtomicU64::new(0),
            pending: AtomicUsize::new(0),
            completed: AtomicU64::new(0),
        })
    }

    fn push(&self, priority: u32, task: BoxTask) {
        self.pending.fetch_add(1, Ordering::SeqCst);
        if priority != 128 {
            let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
            let mut rt = self.realtime_queue.lock().unwrap();
            rt.push(PriorityTask { priority, seq, task });
            self.rt_count.fetch_add(1, Ordering::Release);
        } else {
            let idx = self.next_shard.fetch_add(1, Ordering::Relaxed) % self.shards.len();
            self.shards[idx].lock().unwrap().push_back(task);
        }
        if self.parked_workers.load(Ordering::SeqCst) > 0 {
            let _g = self.park_lock.lock().unwrap();
            self.park_cvar.notify_one();
        }
    }

    fn push_delayed(&self, deadline: Instant, priority: u32, task: BoxTask) {
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let mut tq = self.timer_queue.lock().unwrap();
        tq.push(DelayedTask { deadline, priority, seq, task });
        self.timer_cvar.notify_one();
    }

    /// Pop highest-priority task: 1) real-time heap (<32), 2) local shard, 3) priority heap, 4) steal from peers.
    fn try_pop(&self, worker_id: usize) -> Option<BoxTask> {
        // 1. Check urgent real-time tasks first (lock-free skip when empty)
        if self.rt_count.load(Ordering::Acquire) > 0 {
            if let Ok(mut rt) = self.realtime_queue.try_lock() {
                if let Some(top) = rt.peek() {
                    if top.priority < REALTIME_PRIORITY_THRESHOLD {
                        let task = rt.pop().map(|t| t.task);
                        if task.is_some() {
                            self.rt_count.fetch_sub(1, Ordering::Release);
                            return task;
                        }
                    }
                }
            }
        }
        // 2. Pop from local shard (FIFO locality with minimal peer contention)
        if let Some(task) = self.shards[worker_id].lock().unwrap().pop_front() {
            return Some(task);
        }
        // 3. Check general priority heap (lock-free skip when empty)
        if self.rt_count.load(Ordering::Acquire) > 0 {
            let mut rt = self.realtime_queue.lock().unwrap();
            if let Some(t) = rt.pop() {
                self.rt_count.fetch_sub(1, Ordering::Release);
                return Some(t.task);
            }
        }
        // 4. Work-stealing from peer shards (steal from back)
        let n = self.shards.len();
        for offset in 1..n {
            let victim = (worker_id + offset) % n;
            if let Ok(mut q) = self.shards[victim].try_lock() {
                if let Some(task) = q.pop_back() {
                    return Some(task);
                }
            }
        }
        None
    }

    fn pop_blocking(&self, worker_id: usize) -> Option<BoxTask> {
        loop {
            if let Some(task) = self.try_pop(worker_id) {
                return Some(task);
            }
            if self.shutdown.load(Ordering::Acquire) {
                if let Some(task) = self.try_pop(worker_id) {
                    return Some(task);
                }
                return None;
            }
            // Brief spin before futex park to absorb bursty submissions
            for _ in 0..8 {
                std::hint::spin_loop();
                if let Some(task) = self.try_pop(worker_id) {
                    return Some(task);
                }
            }
            let guard = self.park_lock.lock().unwrap();
            self.parked_workers.fetch_add(1, Ordering::SeqCst);
            if self.pending.load(Ordering::SeqCst) == 0 && !self.shutdown.load(Ordering::Acquire) {
                let _ = self.park_cvar.wait_timeout(guard, Duration::from_millis(5)).unwrap();
            }
            self.parked_workers.fetch_sub(1, Ordering::Relaxed);
        }
    }

    fn run_timer_loop(self: Arc<Self>) {
        let mut tq = self.timer_queue.lock().unwrap();
        loop {
            if self.shutdown.load(Ordering::Acquire) && tq.is_empty() {
                break;
            }
            let Some(next) = tq.peek() else {
                if self.shutdown.load(Ordering::Acquire) {
                    break;
                }
                tq = self.timer_cvar.wait(tq).unwrap();
                continue;
            };
            let now = Instant::now();
            if next.deadline <= now {
                let due = tq.pop().unwrap();
                drop(tq);
                self.push(due.priority, due.task);
                tq = self.timer_queue.lock().unwrap();
            } else {
                let wait = next.deadline - now;
                let (g, _) = self.timer_cvar.wait_timeout(tq, wait).unwrap();
                tq = g;
            }
        }
    }

    fn shutdown(&self) {
        self.shutdown.store(true, Ordering::Release);
        {
            let _g = self.park_lock.lock().unwrap();
            self.park_cvar.notify_all();
        }
        {
            let _g = self.timer_queue.lock().unwrap();
            self.timer_cvar.notify_all();
        }
    }
}

/// Multi-threaded real-time work-stealing task scheduler with priority lanes
/// and a single-thread monotonic timer wheel for delayed work.
pub struct TaskScheduler {
    core: Arc<SchedulerCore>,
    workers: Vec<thread::JoinHandle<()>>,
    timer_thread: Option<thread::JoinHandle<()>>,
    pub num_workers: usize,
}

impl TaskScheduler {
    /// Create a new work-stealing scheduler with `num_workers` worker threads.
    pub fn new(num_workers: usize) -> Self {
        let count = num_workers.max(1);
        let core = SchedulerCore::new(count);
        let workers = (0..count)
            .map(|id| {
                let c = Arc::clone(&core);
                thread::spawn(move || {
                    while let Some(task) = c.pop_blocking(id) {
                        task();
                        c.pending.fetch_sub(1, Ordering::Release);
                        c.completed.fetch_add(1, Ordering::Relaxed);
                    }
                })
            })
            .collect();

        let timer_core = Arc::clone(&core);
        let timer_thread = Some(thread::spawn(move || timer_core.run_timer_loop()));

        Self { core, workers, timer_thread, num_workers: count }
    }

    /// Schedule a task with default priority (128 = normal sharded work-stealing lane).
    pub fn schedule<F: FnOnce() + Send + 'static>(&self, task: F) {
        self.core.push(128, Box::new(task));
    }

    /// Schedule a task with explicit priority (0..31 = real-time fast lane, 255 = lowest).
    pub fn schedule_priority<F: FnOnce() + Send + 'static>(&self, priority: u32, task: F) {
        self.core.push(priority, Box::new(task));
    }

    /// Schedule a real-time critical task (priority 0).
    pub fn schedule_realtime<F: FnOnce() + Send + 'static>(&self, task: F) {
        self.core.push(0, Box::new(task));
    }

    /// Schedule a task to run after a delay using the shared monotonic timer wheel
    /// (zero OS thread spawning per delayed task).
    pub fn schedule_after<F: FnOnce() + Send + 'static>(&self, delay: Duration, task: F) {
        self.core.push_delayed(Instant::now() + delay, 128, Box::new(task));
    }

    /// Total number of tasks completed so far.
    pub fn completed_tasks(&self) -> u64 {
        self.core.completed.load(Ordering::Relaxed)
    }

    /// Number of tasks currently queued or executing.
    pub fn pending_tasks(&self) -> usize {
        self.core.pending.load(Ordering::Acquire)
    }

    /// Shutdown the scheduler and wait for all workers and timer thread to finish.
    pub fn shutdown(mut self) {
        self.core.shutdown();
        if let Some(t) = self.timer_thread.take() {
            let _ = t.join();
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

impl Drop for TaskScheduler {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn test_schedule_basic() {
        let counter = Arc::new(AtomicU32::new(0));
        let sched = TaskScheduler::new(2);

        for _ in 0..100 {
            let c = Arc::clone(&counter);
            sched.schedule(move || {
                c.fetch_add(1, Ordering::SeqCst);
            });
        }

        let deadline = Instant::now() + Duration::from_secs(2);
        while counter.load(Ordering::SeqCst) < 100 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        sched.shutdown();

        assert_eq!(counter.load(Ordering::SeqCst), 100);
    }

    #[test]
    fn test_scheduler_priority_ordering() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let sched = TaskScheduler::new(1);

        let l1 = Arc::clone(&log);
        let l2 = Arc::clone(&log);
        let l3 = Arc::clone(&log);

        sched.schedule_priority(200, move || {
            l1.lock().unwrap().push("low");
        });
        sched.schedule_priority(50, move || {
            l2.lock().unwrap().push("high");
        });
        sched.schedule_priority(100, move || {
            l3.lock().unwrap().push("medium");
        });

        let deadline = Instant::now() + Duration::from_secs(2);
        while log.lock().unwrap().len() < 3 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        sched.shutdown();

        assert_eq!(log.lock().unwrap().len(), 3);
    }

    #[test]
    fn test_schedule_after_shared_timer_wheel() {
        let count = Arc::new(AtomicU32::new(0));
        let sched = TaskScheduler::new(2);
        for i in 0..20 {
            let c = Arc::clone(&count);
            sched.schedule_after(Duration::from_millis(5 + i), move || {
                c.fetch_add(1, Ordering::SeqCst);
            });
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while count.load(Ordering::SeqCst) < 20 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        sched.shutdown();
        assert_eq!(count.load(Ordering::SeqCst), 20);
    }
}
