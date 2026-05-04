//! TLPI §23.6 — POSIX timer with `SIGEV_NONE` — poll with `timer_gettime` (`ptmr_null_evp`, TLPI §23.6.3).
//!
//! POSIX per-process timers (`timer_create(2)`) support three notification modes:
//! - `SIGEV_SIGNAL`: deliver a signal when the timer expires.
//! - `SIGEV_THREAD`: invoke a thread function (not in nix; emulated here).
//! - `SIGEV_NONE`: no notification — the application polls with `timer_gettime`.
//!
//! `SIGEV_NONE` is the simplest mode: the kernel tracks the timer but never
//! interrupts the process.  The application must poll `timer_gettime(2)` to
//! detect expiry (it returns `None` / `it_value = 0` when the timer has fired).
//! This avoids signal handler complexity but is only appropriate when polling
//! overhead is acceptable.
//!
//! Key syscalls: `timer_create(2)`, `timer_settime(2)`, `timer_gettime(2)`.
use std::thread;
use std::time::Duration;

use anyhow::Result;
use nix::sys::signal::{SigEvent, SigevNotify};
use nix::sys::time::TimeSpec;
use nix::sys::timer::{Expiration, Timer, TimerSetTimeFlags};
use nix::time::ClockId;

fn run() -> Result<()> {
    let sigevent = SigEvent::new(SigevNotify::SigevNone);
    let mut timer = Timer::new(ClockId::CLOCK_REALTIME, sigevent)
        .map_err(|e| anyhow::anyhow!("timer_create: {e}"))?;
    timer
        .set(
            Expiration::OneShot(TimeSpec::from(Duration::from_secs(1))),
            TimerSetTimeFlags::empty(),
        )
        .map_err(|e| anyhow::anyhow!("timer_settime: {e}"))?;

    println!("POSIX SIGEV_NONE timer armed (1s one-shot); polling with timer_gettime...");
    loop {
        match timer
            .get()
            .map_err(|e| anyhow::anyhow!("timer_gettime: {e}"))?
        {
            None => {
                println!("Timer expired");
                break;
            }
            Some(Expiration::OneShot(ts)) => {
                println!("Time remaining: {}.{:09}s", ts.tv_sec(), ts.tv_nsec());
            }
            Some(_) => {}
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
