//! TLPI §23.6 — `clock_nanosleep(2)`: high-resolution sleep against a specific clock.
//!
//! `clock_nanosleep(2)` extends `nanosleep(2)` in two ways:
//! 1. It lets you choose the clock source (`CLOCK_REALTIME`, `CLOCK_MONOTONIC`, etc.).
//! 2. With `TIMER_ABSTIME` it accepts an *absolute* wakeup time rather than a
//!    relative duration, which eliminates accumulated drift in periodic loops:
//!    instead of "sleep 100ms each iteration" (drifts by interrupt latency),
//!    you compute `next_wakeup += 100ms` and always sleep to an exact future time.
//!
//! Without `TIMER_ABSTIME` the behaviour is identical to `nanosleep(2)` but
//! with the chosen clock.
//!
//! Key syscall: `clock_nanosleep(2)`. Crate: `nix::time::clock_nanosleep`.
//!
//! Usage: `t_clock_nanosleep` secs [nsecs] [abs]
//!   abs = use `TIMER_ABSTIME` (absolute time from epoch), otherwise relative
use anyhow::{Context, Result};
use nix::sys::time::TimeSpec;
use nix::time::{ClockId, ClockNanosleepFlags, clock_nanosleep};
use rustix::time::{ClockId as RustixClock, clock_gettime};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} secs [nsecs] [abs]", args[0]);

    let secs: i64 = args[1].parse().context("secs")?;
    let nsecs: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let absolute = args.get(3).is_some_and(|s| s == "abs");

    let req = if absolute {
        // Compute wakeup time = now + requested offset; the call will sleep
        // until this absolute moment on CLOCK_REALTIME.
        let now = clock_gettime(RustixClock::Realtime);
        TimeSpec::new(now.tv_sec + secs, now.tv_nsec + nsecs)
    } else {
        // Relative sleep: sleep for exactly secs.nsecs from now.
        TimeSpec::new(secs, nsecs)
    };

    let flags = if absolute {
        // TIMER_ABSTIME: req is an absolute clock value, not a duration.
        ClockNanosleepFlags::TIMER_ABSTIME
    } else {
        ClockNanosleepFlags::empty()
    };

    let start = std::time::Instant::now();
    clock_nanosleep(ClockId::CLOCK_REALTIME, flags, &req)
        .map_err(|e| anyhow::anyhow!("clock_nanosleep: {e}"))?;

    println!("Slept — elapsed: {:.3}s", start.elapsed().as_secs_f64());
    Ok(())
}
