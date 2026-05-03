/// TLPI §10.1 — `clock_settime(CLOCK_REALTIME)` set system clock.
///
/// Requires `CAP_SYS_TIME`. Usage: `t_stime` seconds-since-epoch
///
/// **Dangerous**: sets the system clock. Run only in an isolated environment.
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
    // SAFETY: clock_settime is safe to call; it will fail with EPERM without CAP_SYS_TIME.
    clock_settime(ClockId::Realtime, new_ts).context("clock_settime (needs CAP_SYS_TIME)")?;

    let after = clock_gettime(ClockId::Realtime);
    println!("After:  {} sec", after.tv_sec);

    Ok(())
}
