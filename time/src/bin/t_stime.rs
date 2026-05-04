//! TLPI §10.1 — `clock_settime(CLOCK_REALTIME)`: set the system realtime clock.
//!
//! Demonstrates `clock_settime(2)`, the modern replacement for `stime(2)`.
//! Requires the `CAP_SYS_TIME` capability (held by root or processes given it
//! explicitly via `setcap cap_sys_time+ep binary`).
//!
//! Why this is important:
//! - Setting the clock backward can cause programs that measure elapsed time
//!   with `CLOCK_REALTIME` to behave incorrectly (negative durations).
//! - NTP uses `adjtime(3)` / `adjtimex(2)` instead of `clock_settime` to slew
//!   the clock gradually, avoiding discontinuities.
//!
//! **Warning**: Run only in an isolated test environment — setting the system
//! clock affects all processes on the host.
//!
//! Key syscall: `clock_settime(2)`. Crate: `rustix::time::clock_settime`.
//!
//! Usage: `t_stime` seconds-since-epoch
use anyhow::{Context, Result};
use rustix::time::{ClockId, Timespec, clock_gettime, clock_settime};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} seconds-since-epoch", args[0]);

    let secs: i64 = args[1]
        .parse()
        .context("seconds-since-epoch must be an integer")?;

    let before = clock_gettime(ClockId::Realtime);
    println!("Before: {} sec", before.tv_sec);

    let new_ts = Timespec {
        tv_sec: secs,
        tv_nsec: 0,
    };
    // clock_settime(CLOCK_REALTIME, ...) changes the system-wide wall-clock.
    // Returns EPERM if the process lacks CAP_SYS_TIME.
    // SAFETY: clock_settime is safe to call; it will fail with EPERM without CAP_SYS_TIME.
    clock_settime(ClockId::Realtime, new_ts).context("clock_settime (needs CAP_SYS_TIME)")?;

    let after = clock_gettime(ClockId::Realtime);
    println!("After:  {} sec", after.tv_sec);

    Ok(())
}
