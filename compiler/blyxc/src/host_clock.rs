use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(crate) fn clock_ns() -> i64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let elapsed = ORIGIN.get_or_init(Instant::now).elapsed().as_nanos();
    i64::try_from(elapsed).unwrap_or(i64::MAX)
}

pub(crate) fn deadline_wait(target_ns: i64) -> i64 {
    let slack = target_ns.saturating_sub(clock_ns());
    let mut remaining = slack;
    while remaining > 0 {
        std::thread::sleep(Duration::from_nanos(remaining as u64));
        remaining = target_ns.saturating_sub(clock_ns());
    }
    slack
}
