//! TLPI §23.6 — `clock_nanosleep(2)` with absolute wakeup time.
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
        let now = clock_gettime(RustixClock::Realtime);
        TimeSpec::new(now.tv_sec + secs, now.tv_nsec + nsecs)
    } else {
        TimeSpec::new(secs, nsecs)
    };

    let flags = if absolute {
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
