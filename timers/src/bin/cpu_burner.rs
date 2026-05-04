//! TLPI §23 — CPU-intensive loop for timer testing (`cpu_burner`, TLPI §23.1).
//!
//! Spins on CPU for the given number of seconds (default 5), capped with `SIGALRM`.
//! Prints approximate elapsed real time.
//!
//! Usage: `cpu_burner [seconds]`
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::alarm;

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn sigalrm_handler(_sig: i32) {
    // async-signal-safe: only atomic store
    STOP.store(true, Ordering::Relaxed);
}

fn main() -> Result<()> {
    let secs: u32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5)
        .min(5); // cap to 5 seconds

    let sa = SigAction::new(
        SigHandler::Handler(sigalrm_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigalrm_handler is async-signal-safe; SA_RESTART is appropriate here.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    alarm::set(secs); // arm SIGALRM to cap burn duration; previous alarm discarded

    println!("Burning CPU for up to {secs}s...");
    let start = Instant::now();

    let mut counter: u64 = 0;
    loop {
        if STOP.load(Ordering::Relaxed) {
            break;
        }
        counter = counter.wrapping_add(1);
    }

    let elapsed = start.elapsed();
    println!(
        "Done. elapsed={:.3}s  iterations={}",
        elapsed.as_secs_f64(),
        counter
    );

    Ok(())
}
