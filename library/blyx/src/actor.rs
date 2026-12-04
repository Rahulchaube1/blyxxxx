// Blyx Actor Model — M:N lightweight multiplexed actors + lock-free round-robin pools
// Created by Rahul Chaube — https://blyx-lang.space
// Open Source — MIT + Apache 2.0

use crate::scheduler::TaskScheduler;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;

/// Maximum messages processed per scheduling slice in `ActorSystem` to bound tail latency.
const DEFAULT_BATCH_SIZE: usize = 64;

/// Core Actor trait — implement this to define actor behaviour.
pub trait Actor: Send + 'static {
    type Message: Send;
    /// Called for each message delivered to this actor.
    fn handle(&mut self, msg: Self::Message);
    /// Called once before the actor starts processing messages.
    fn on_start(&mut self) {}
    /// Called once after the actor stops (channel closed or terminate).
    fn on_stop(&mut self) {}
}

/// A handle to a running actor — can send messages and join the actor thread.
pub struct ActorHandle<M: Send + 'static> {
    sender: Sender<ActorMessage<M>>,
    thread: Option<thread::JoinHandle<()>>,
}

enum ActorMessage<M> {
    User(M),
    Stop,
}

impl<M: Send + 'static> ActorHandle<M> {
    /// Send a message to the actor. Non-blocking.
    pub fn send(&self, msg: M) -> Result<(), ActorError> {
        self.sender.send(ActorMessage::User(msg)).map_err(|_| ActorError::Disconnected)
    }

    /// Send a stop signal and wait for the actor to finish.
    pub fn stop(mut self) -> Result<(), ActorError> {
        let _ = self.sender.send(ActorMessage::Stop);
        if let Some(h) = self.thread.take() {
            h.join().map_err(|_| ActorError::ThreadPanic)?;
        }
        Ok(())
    }

    /// Wait for the actor thread to finish (blocks until channel closes).
    pub fn join(mut self) -> Result<(), ActorError> {
        drop(self.sender);
        if let Some(h) = self.thread.take() {
            h.join().map_err(|_| ActorError::ThreadPanic)?;
        }
        Ok(())
    }

    /// Check if the actor thread is still alive.
    pub fn is_alive(&self) -> bool {
        self.thread.as_ref().map(|t| !t.is_finished()).unwrap_or(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorError {
    Disconnected,
    ThreadPanic,
    QueueFull,
}

impl std::fmt::Display for ActorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ActorError::Disconnected => write!(f, "Actor channel disconnected"),
            ActorError::ThreadPanic => write!(f, "Actor thread panicked"),
            ActorError::QueueFull => write!(f, "Actor message queue is full"),
        }
    }
}

/// Spawn an actor in its own dedicated OS thread and return a handle to communicate with it.
pub fn spawn_actor<A: Actor>(mut actor: A) -> ActorHandle<A::Message> {
    let (sender, receiver): (Sender<ActorMessage<A::Message>>, Receiver<ActorMessage<A::Message>>) =
        channel();

    let handle = thread::spawn(move || {
        actor.on_start();
        loop {
            match receiver.recv() {
                Ok(ActorMessage::User(msg)) => actor.handle(msg),
                Ok(ActorMessage::Stop) | Err(_) => break,
            }
        }
        actor.on_stop();
    });

    ActorHandle { sender, thread: Some(handle) }
}

/// Spawn multiple identical actors and return a lock-free round-robin dispatcher.
pub fn spawn_pool<A, F>(count: usize, factory: F) -> ActorPool<A::Message>
where
    A: Actor,
    F: Fn(usize) -> A,
{
    let handles: Vec<ActorHandle<A::Message>> =
        (0..count).map(|i| spawn_actor(factory(i))).collect();

    ActorPool { handles, next: AtomicUsize::new(0) }
}

/// A pool of actors with lock-free atomic round-robin dispatch.
pub struct ActorPool<M: Send + 'static> {
    handles: Vec<ActorHandle<M>>,
    next: AtomicUsize,
}

impl<M: Send + Clone + 'static> ActorPool<M> {
    /// Send a message to the next actor in lock-free round-robin order.
    #[inline]
    pub fn send(&self, msg: M) -> Result<(), ActorError> {
        if self.handles.is_empty() {
            return Err(ActorError::Disconnected);
        }
        let idx = self.next.fetch_add(1, Ordering::Relaxed) % self.handles.len();
        self.handles[idx].send(msg)
    }

    /// Broadcast a message to all actors in the pool.
    pub fn broadcast(&self, msg: M) -> Vec<Result<(), ActorError>> {
        self.handles.iter().map(|h| h.send(msg.clone())).collect()
    }

    /// Number of actors in the pool.
    pub fn len(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// M:N Lightweight Multiplexed Real-Time Actor System
// ─────────────────────────────────────────────────────────────────────────────

struct LightActorState<A: Actor> {
    actor: A,
    batch: Vec<A::Message>,
}

struct LightActorCell<A: Actor> {
    state: Mutex<LightActorState<A>>,
    mailbox: Mutex<VecDeque<A::Message>>,
    capacity: Option<usize>,
    priority: u32,
    scheduled: AtomicBool,
    stopped: AtomicBool,
    started: AtomicBool,
}

impl<A: Actor> LightActorCell<A> {
    fn schedule_if_needed(self: &Arc<Self>, scheduler: &Arc<TaskScheduler>) {
        if self.scheduled.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok()
        {
            let cell = Arc::clone(self);
            let sched = Arc::clone(scheduler);
            scheduler.schedule_priority(self.priority, move || {
                cell.run_slice(&sched);
            });
        }
    }

    fn run_slice(self: Arc<Self>, scheduler: &Arc<TaskScheduler>) {
        let has_more;
        {
            let mut st = self.state.lock().unwrap();
            if !self.started.swap(true, Ordering::AcqRel) {
                st.actor.on_start();
            }
            // Drain up to DEFAULT_BATCH_SIZE messages in ONE lock acquisition
            st.batch.clear();
            {
                let mut mb = self.mailbox.lock().unwrap();
                let count = mb.len().min(DEFAULT_BATCH_SIZE);
                for _ in 0..count {
                    if let Some(m) = mb.pop_front() {
                        st.batch.push(m);
                    }
                }
                has_more = !mb.is_empty();
            }
            let LightActorState { actor, batch } = &mut *st;
            for msg in batch.drain(..) {
                actor.handle(msg);
            }
            if !has_more
                && self.stopped.load(Ordering::Acquire)
                && self.mailbox.lock().unwrap().is_empty()
            {
                actor.on_stop();
                self.scheduled.store(false, Ordering::Release);
                return;
            }
        }

        // Release scheduling token, then re-check mailbox to prevent lost wakeups.
        self.scheduled.store(false, Ordering::Release);
        if has_more
            || !self.mailbox.lock().unwrap().is_empty()
            || self.stopped.load(Ordering::Acquire)
        {
            self.schedule_if_needed(scheduler);
        }
    }
}

/// Handle to a lightweight multiplexed actor running on an `ActorSystem`.
pub struct LightActorRef<A: Actor> {
    cell: Arc<LightActorCell<A>>,
    scheduler: Arc<TaskScheduler>,
}

impl<A: Actor> Clone for LightActorRef<A> {
    fn clone(&self) -> Self {
        Self { cell: Arc::clone(&self.cell), scheduler: Arc::clone(&self.scheduler) }
    }
}

impl<A: Actor> LightActorRef<A> {
    /// Enqueue a message without blocking and schedule the actor on the worker pool.
    pub fn send(&self, msg: A::Message) -> Result<(), ActorError> {
        if self.cell.stopped.load(Ordering::Acquire) {
            return Err(ActorError::Disconnected);
        }
        {
            let mut mb = self.cell.mailbox.lock().unwrap();
            if let Some(cap) = self.cell.capacity {
                if mb.len() >= cap {
                    return Err(ActorError::QueueFull);
                }
            }
            mb.push_back(msg);
        }
        self.cell.schedule_if_needed(&self.scheduler);
        Ok(())
    }

    /// Request graceful stop after draining currently queued messages.
    pub fn stop(&self) {
        self.cell.stopped.store(true, Ordering::Release);
        self.cell.schedule_if_needed(&self.scheduler);
    }
}

/// High-density M:N actor runtime multiplexing thousands of actors onto a fixed
/// work-stealing `TaskScheduler` with bounded per-turn batching for low tail latency.
pub struct ActorSystem {
    scheduler: Arc<TaskScheduler>,
}

impl ActorSystem {
    /// Create a new actor system backed by `num_workers` work-stealing threads.
    pub fn new(num_workers: usize) -> Self {
        Self { scheduler: Arc::new(TaskScheduler::new(num_workers)) }
    }

    /// Spawn a lightweight actor with default priority and unbounded mailbox.
    pub fn spawn<A: Actor>(&self, actor: A) -> LightActorRef<A> {
        self.spawn_with_options(actor, 128, None)
    }

    /// Spawn a lightweight actor with explicit scheduling priority (`0..31` = real-time lane)
    /// and optional bounded mailbox capacity for backpressure.
    pub fn spawn_with_options<A: Actor>(
        &self,
        actor: A,
        priority: u32,
        mailbox_capacity: Option<usize>,
    ) -> LightActorRef<A> {
        let cell = Arc::new(LightActorCell {
            state: Mutex::new(LightActorState { actor, batch: Vec::new() }),
            mailbox: Mutex::new(VecDeque::new()),
            capacity: mailbox_capacity,
            priority,
            scheduled: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            started: AtomicBool::new(false),
        });
        LightActorRef { cell, scheduler: Arc::clone(&self.scheduler) }
    }

    pub fn completed_slices(&self) -> u64 {
        self.scheduler.completed_tasks()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use std::time::{Duration, Instant};

    struct CounterActor {
        count: Arc<AtomicU32>,
    }

    impl Actor for CounterActor {
        type Message = u32;
        fn handle(&mut self, msg: u32) {
            self.count.fetch_add(msg, Ordering::Relaxed);
        }
    }

    #[test]
    fn test_actor_spawn_and_send() {
        let count = Arc::new(AtomicU32::new(0));
        let actor = CounterActor { count: Arc::clone(&count) };
        let handle = spawn_actor(actor);

        handle.send(5).unwrap();
        handle.send(10).unwrap();
        handle.send(3).unwrap();
        handle.stop().unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 18);
    }

    #[test]
    fn test_actor_on_start_on_stop() {
        struct LifecycleActor {
            started: Arc<AtomicBool>,
            stopped: Arc<AtomicBool>,
        }
        impl Actor for LifecycleActor {
            type Message = ();
            fn handle(&mut self, _: ()) {}
            fn on_start(&mut self) {
                self.started.store(true, Ordering::SeqCst);
            }
            fn on_stop(&mut self) {
                self.stopped.store(true, Ordering::SeqCst);
            }
        }

        let started = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));
        let a = LifecycleActor { started: Arc::clone(&started), stopped: Arc::clone(&stopped) };
        let h = spawn_actor(a);
        h.stop().unwrap();

        assert!(started.load(Ordering::SeqCst));
        assert!(stopped.load(Ordering::SeqCst));
    }

    #[test]
    fn test_multiplexed_actor_system_runs_thousands_of_actors() {
        let sys = ActorSystem::new(2);
        let total = Arc::new(AtomicU32::new(0));
        let actors: Vec<_> =
            (0..2_000).map(|_| sys.spawn(CounterActor { count: Arc::clone(&total) })).collect();
        for a in &actors {
            a.send(1).unwrap();
            a.send(2).unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while total.load(Ordering::Relaxed) < 6_000 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(total.load(Ordering::SeqCst), 6_000);
    }

    #[test]
    fn test_bounded_mailbox_backpressure() {
        struct SlowActor;
        impl Actor for SlowActor {
            type Message = u32;
            fn handle(&mut self, _: u32) {
                thread::sleep(Duration::from_millis(20));
            }
        }
        let sys = ActorSystem::new(1);
        let a = sys.spawn_with_options(SlowActor, 128, Some(1));
        let mut saw_full = false;
        for i in 0..10 {
            if matches!(a.send(i), Err(ActorError::QueueFull)) {
                saw_full = true;
                break;
            }
        }
        assert!(saw_full);
    }
}
