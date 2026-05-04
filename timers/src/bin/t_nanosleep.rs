//! TLPI §23.4 — `nanosleep(2)`: sleep with nanosecond precision.
//!
//! `nanosleep(2)` is the POSIX replacement for `sleep(3)` / `usleep(3)`:
//! it accepts a `timespec` (sec + nsec) and is interruptible by signals.
//!
//! When interrupted by a signal (`EINTR`), `nanosleep` fills the `rem` (remaining
//! time) argument so the caller can restart the sleep for the remainder —
//! demonstrating the standard "retry on EINTR" pattern for sleeps.
//!
//! Note: `nanosleep` measures relative real time.  Use `clock_nanosleep` with
//! `TIMER_ABSTIME` for drift-free periodic wakeups.
//!
//! Key syscall: `nanosleep(2)`.
//!
//! Usage: `t_nanosleep` secs [nsecs]
use anyhow::{Context, Result};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} secs [nsecs]", args[0]);

    let secs: i64 = args[1].parse().context("secs")?;
    let nsecs: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);

    let mut req = libc::timespec {
        tv_sec: secs,
        tv_nsec: nsecs,
    };
    let mut rem = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };

    let start = std::time::Instant::now();
    loop {
        // SAFETY: req and rem are valid timespec structs.
        let ret = unsafe { libc::nanosleep(&raw const req, &raw mut rem) };
        if ret == 0 {
            // Sleep completed without interruption.
            println!(
                "Slept {secs}.{nsecs:09}s — elapsed: {:.3}s",
                start.elapsed().as_secs_f64()
            );
            break;
        }
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::EINTR) {
            // Signal interrupted the sleep; `rem` holds how much time was left.
            // Copy `rem` into `req` and restart to complete the requested duration.
            println!("Interrupted — remaining {}.{:09}s", rem.tv_sec, rem.tv_nsec);
            req = rem;
            rem = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
        } else {
            return Err(anyhow::anyhow!("nanosleep: {err}"));
        }
    }

    Ok(())
}
