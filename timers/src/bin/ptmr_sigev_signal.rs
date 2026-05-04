//! TLPI §23.6 — POSIX timer with `SIGEV_SIGNAL` notification (`ptmr_sigev_signal`, TLPI §23.6.1).
//!
//! Creates a `CLOCK_REALTIME` timer that fires every 500ms via `SIGALRM`.
//! Handler increments a counter; main loop counts 5 expirations then exits.
//!
//! Usage: `ptmr_sigev_signal`
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigEvent, SigHandler, SigSet, SigevNotify, Signal, sigaction,
};
use nix::sys::time::TimeSpec;
use nix::sys::timer::{Expiration, Timer, TimerSetTimeFlags};
use nix::time::ClockId;
use nix::unistd::pause;

static SIGALRM_COUNT: AtomicU32 = AtomicU32::new(0);

extern "C" fn sigalrm_handler(_sig: i32) {
    // async-signal-safe: only atomic add
    SIGALRM_COUNT.fetch_add(1, Ordering::Relaxed);
}

fn run() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigalrm_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigalrm_handler is async-signal-safe; SA_RESTART is appropriate here.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    let sigevent = SigEvent::new(SigevNotify::SigevSignal {
        signal: Signal::SIGALRM,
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

    println!("POSIX SIGEV_SIGNAL timer armed (500ms interval); waiting for 5 expirations...");
    while SIGALRM_COUNT.load(Ordering::Relaxed) < 5 {
        pause();
    }
    println!(
        "Received {} SIGALRM expirations",
        SIGALRM_COUNT.load(Ordering::Relaxed)
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
