// Blyx Real-Time Timer System — monotonic clocks, drift-free tickers, atomic cancellation
// Created by Rahul Chaube — https://blyx-lang.space
// Open Source — MIT + Apache 2.0

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Monotonic nanosecond clock anchored to first call (immune to wall-clock jumps).
#[inline]
pub fn monotonic_ns() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// Sleep for the given duration (blocking).
pub fn sleep(duration: Duration) {
    thread::sleep(duration);
}

/// Sleep for `ms` milliseconds (convenience wrapper).
pub fn sleep_ms(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

/// Sleep for `secs` seconds (convenience wrapper).
pub fn sleep_secs(secs: u64) {
    thread::sleep(Duration::from_secs(secs));
}

struct CancelState {
    cancelled: AtomicBool,
    lock: Mutex<()>,
    cvar: Condvar,
}

impl CancelState {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            cancelled: AtomicBool::new(false),
            lock: Mutex::new(()),
            cvar: Condvar::new(),
        })
    }

    #[inline]
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        let _guard = self.lock.lock().unwrap();
        self.cvar.notify_all();
    }

    /// Wait until `deadline` or immediate cancellation. Returns `true` if cancelled.
    fn wait_until(&self, deadline: Instant) -> bool {
        if self.is_cancelled() {
            return true;
        }
        let mut guard = self.lock.lock().unwrap();
        loop {
            if self.is_cancelled() {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (g, _) = self.cvar.wait_timeout(guard, deadline - now).unwrap();
            guard = g;
        }
    }
}

/// Run a callback after a delay in a background thread.
/// Cancelling wakes the timer immediately without waiting for `delay` to expire.
pub fn after<F: FnOnce() + Send + 'static>(delay: Duration, f: F) -> CancellationToken {
    let state = CancelState::new();
    let token = CancellationToken { state: Arc::clone(&state) };
    let deadline = Instant::now() + delay;

    thread::spawn(move || {
        if !state.wait_until(deadline) {
            f();
        }
    });

    token
}

/// Run a callback on a drift-free periodic interval until cancelled.
/// Uses monotonic deadline accumulation (`next += interval`) so callbacks never drift.
pub fn every<F: Fn() + Send + 'static>(interval: Duration, f: F) -> CancellationToken {
    let state = CancelState::new();
    let token = CancellationToken { state: Arc::clone(&state) };

    thread::spawn(move || {
        let mut next = Instant::now() + interval;
        loop {
            if state.wait_until(next) {
                break;
            }
            f();
            next += interval;
            let now = Instant::now();
            if next < now {
                // Skip missed intervals rather than bursting uncontrollably
                next = now + interval;
            }
        }
    });

    token
}

/// Lock-free cancellation token with immediate wakeup notification.
#[derive(Clone)]
pub struct CancellationToken {
    state: Arc<CancelState>,
}

impl CancellationToken {
    /// Cancel the associated timer immediately.
    #[inline]
    pub fn cancel(&self) {
        self.state.cancel();
    }

    /// Check if the timer has been cancelled (lock-free atomic load).
    #[inline]
    pub fn is_cancelled(&self) -> bool {
        self.state.is_cancelled()
    }
}

/// Measure elapsed time with a high-resolution monotonic stopwatch.
pub struct Stopwatch {
    start: Instant,
}

impl Stopwatch {
    pub fn start() -> Self {
        Self { start: Instant::now() }
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn elapsed_ms(&self) -> u128 {
        self.start.elapsed().as_millis()
    }

    pub fn elapsed_us(&self) -> u128 {
        self.start.elapsed().as_micros()
    }

    pub fn elapsed_ns(&self) -> u128 {
        self.start.elapsed().as_nanos()
    }

    pub fn reset(&mut self) {
        self.start = Instant::now();
    }
}

/// Real-time telemetry for periodic deadline-driven loops.
#[derive(Debug, Clone, Copy, Default)]
pub struct JitterStats {
    pub ticks: u64,
    pub deadline_misses: u64,
    pub min_jitter_ns: u64,
    pub max_jitter_ns: u64,
    pub total_jitter_ns: u128,
}

impl JitterStats {
    pub fn avg_jitter_ns(&self) -> u64 {
        if self.ticks == 0 { 0 } else { (self.total_jitter_ns / self.ticks as u128) as u64 }
    }
}

/// Hybrid OS-sleep + spin-wait deterministic real-time periodic ticker.
/// Sleeps through coarse waits to save CPU, then spin-waits the final `spin_window`
/// microseconds for sub-microsecond deadline accuracy.
pub struct PreciseTicker {
    period: Duration,
    spin_window: Duration,
    next_deadline: Instant,
    stats: JitterStats,
}

impl PreciseTicker {
    pub fn new(period: Duration) -> Self {
        Self::with_spin_window(period, Duration::from_micros(250))
    }

    pub fn with_spin_window(period: Duration, spin_window: Duration) -> Self {
        Self {
            period,
            spin_window,
            next_deadline: Instant::now() + period,
            stats: JitterStats { min_jitter_ns: u64::MAX, ..Default::default() },
        }
    }

    /// Block until the next scheduled deadline, recording jitter and overrun metrics.
    /// Returns the lateness in nanoseconds (0 when right on time or early).
    pub fn wait_next(&mut self) -> u64 {
        let target = self.next_deadline;
        let now = Instant::now();
        let overrun = now > target;
        if !overrun {
            let remaining = target - now;
            if remaining > self.spin_window {
                thread::sleep(remaining - self.spin_window);
            }
            while Instant::now() < target {
                std::hint::spin_loop();
            }
        }
        let actual = Instant::now();
        let jitter_ns = actual.saturating_duration_since(target).as_nanos() as u64;

        self.stats.ticks += 1;
        if overrun {
            self.stats.deadline_misses += 1;
        }
        if jitter_ns < self.stats.min_jitter_ns {
            self.stats.min_jitter_ns = jitter_ns;
        }
        if jitter_ns > self.stats.max_jitter_ns {
            self.stats.max_jitter_ns = jitter_ns;
        }
        self.stats.total_jitter_ns += jitter_ns as u128;

        self.next_deadline += self.period;
        if self.next_deadline < actual {
            self.next_deadline = actual + self.period;
        }
        jitter_ns
    }

    pub fn stats(&self) -> JitterStats {
        let mut s = self.stats;
        if s.ticks == 0 {
            s.min_jitter_ns = 0;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sleep_ms() {
        let sw = Stopwatch::start();
        sleep_ms(50);
        assert!(sw.elapsed_ms() >= 40);
    }

    #[test]
    fn test_stopwatch() {
        let sw = Stopwatch::start();
        sleep_ms(10);
        assert!(sw.elapsed().as_millis() >= 5);
    }

    #[test]
    fn test_after_fires() {
        let fired = Arc::new(AtomicBool::new(false));
        let f = Arc::clone(&fired);
        let _token = after(Duration::from_millis(20), move || {
            f.store(true, Ordering::SeqCst);
        });
        sleep_ms(80);
        assert!(fired.load(Ordering::SeqCst));
    }

    #[test]
    fn test_after_cancelled_wakes_immediately() {
        let fired = Arc::new(AtomicBool::new(false));
        let f = Arc::clone(&fired);
        let token = after(Duration::from_secs(10), move || {
            f.store(true, Ordering::SeqCst);
        });
        token.cancel();
        assert!(token.is_cancelled());
        sleep_ms(20);
        assert!(!fired.load(Ordering::SeqCst));
    }

    #[test]
    fn test_precise_ticker_tracks_realtime_jitter() {
        let mut ticker = PreciseTicker::new(Duration::from_millis(5));
        for _ in 0..5 {
            let _ = ticker.wait_next();
        }
        let stats = ticker.stats();
        assert_eq!(stats.ticks, 5);
        assert!(stats.min_jitter_ns <= stats.max_jitter_ns);
        assert!(monotonic_ns() > 0);
    }
}
