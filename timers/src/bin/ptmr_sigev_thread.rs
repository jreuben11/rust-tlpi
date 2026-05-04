//! TLPI §23.6 — POSIX timer with thread notification (`ptmr_sigev_thread`, TLPI §23.6.2).
//!
//! nix does not implement `SIGEV_THREAD`; this binary uses `SIGEV_SIGNAL` (→ `SIGUSR1`)
//! plus a dedicated thread calling `sigwait` — equivalent behaviour without the C-only API.
//!
//! Counts 5 timer expirations (500ms interval) then exits.
//!
//! Usage: `ptmr_sigev_thread`
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::Result;
use nix::sys::signal::{SigEvent, SigSet, SigevNotify, SigmaskHow, Signal, pthread_sigmask};
use nix::sys::time::TimeSpec;
use nix::sys::timer::{Expiration, Timer, TimerSetTimeFlags};
use nix::time::ClockId;

static EXPIRY_COUNT: AtomicU32 = AtomicU32::new(0);
static DONE: AtomicBool = AtomicBool::new(false);

fn run() -> Result<()> {
    // Block SIGUSR1 in main thread so the notification thread catches it via sigwait.
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    pthread_sigmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("pthread_sigmask: {e}"))?;

    // Notification thread: catches SIGUSR1 via sigwait, mimicking SIGEV_THREAD callbacks.
    let _ = thread::spawn(|| {
        let mut set = SigSet::empty();
        set.add(Signal::SIGUSR1);
        while !DONE.load(Ordering::Relaxed) {
            if set.wait().is_ok() {
                EXPIRY_COUNT.fetch_add(1, Ordering::Relaxed);
            }
        }
    });

    let sigevent = SigEvent::new(SigevNotify::SigevSignal {
        signal: Signal::SIGUSR1,
        si_value: 0,
    });
    let mut timer = Timer::new(ClockId::CLOCK_REALTIME, sigevent)
        .map_err(|e| anyhow::anyhow!("timer_create: {e}"))?;
    timer
        .set(
            Expiration::Interval(TimeSpec::from(Duration::from_millis(500))),
            TimerSetTimeFlags::empty(),
        )
        .map_err(|e| anyhow::anyhow!("timer_settime: {e}"))?;

    println!(
        "POSIX SIGEV_SIGNAL+sigwait-thread timer (500ms interval); waiting for 5 expirations..."
    );
    while EXPIRY_COUNT.load(Ordering::Relaxed) < 5 {
        thread::sleep(Duration::from_millis(100));
    }

    DONE.store(true, Ordering::Relaxed);
    println!(
        "Thread-notified timer expired {} times",
        EXPIRY_COUNT.load(Ordering::Relaxed)
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
