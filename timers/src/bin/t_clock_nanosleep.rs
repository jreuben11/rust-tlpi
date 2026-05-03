/// TLPI §23.6 — `clock_nanosleep(2)` with absolute wakeup time.
///
/// Usage: `t_clock_nanosleep` secs [nsecs] [abs]
///   abs = use `TIMER_ABSTIME` (absolute time from epoch), otherwise relative
use anyhow::{Context, Result};
use rustix::time::{ClockId, clock_gettime};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} secs [nsecs] [abs]", args[0]);

    let secs: i64 = args[1].parse().context("secs")?;
    let nsecs: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let absolute = args.get(3).is_some_and(|s| s == "abs");

    let req = if absolute {
        let now = clock_gettime(ClockId::Realtime);
        libc::timespec {
            tv_sec: now.tv_sec + secs,
            tv_nsec: now.tv_nsec + nsecs,
        }
    } else {
        libc::timespec { tv_sec: secs, tv_nsec: nsecs }
    };

    let flags = if absolute { libc::TIMER_ABSTIME } else { 0 };

    let start = std::time::Instant::now();
    // SAFETY: ClockId::Realtime is valid; req is a valid timespec.
    let ret = unsafe {
        libc::clock_nanosleep(libc::CLOCK_REALTIME, flags, &raw const req, std::ptr::null_mut())
    };

    if ret == 0 {
        println!("Slept — elapsed: {:.3}s", start.elapsed().as_secs_f64());
    } else {
        return Err(anyhow::anyhow!("clock_nanosleep returned {ret}"));
    }

    Ok(())
}
