//! TLPI §20 — Portable signal-handler installation helper (`signal_functions`).
//!
//! Provides a `signal_install` helper that wraps `sigaction` with `SA_RESTART`
//! for portable, persistent signal handler registration.
//!
//! Usage: `signal_functions`
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};

static USR1_COUNT: AtomicU32 = AtomicU32::new(0);

extern "C" fn usr1_handler(_sig: i32) {
    USR1_COUNT.fetch_add(1, Ordering::Relaxed);
}

/// Install `handler` for `sig` using `sigaction` with `SA_RESTART`.
/// Returns the previous `SigHandler` on success.
fn signal_install(sig: Signal, handler: SigHandler) -> Result<SigHandler> {
    let sa = SigAction::new(handler, SaFlags::SA_RESTART, SigSet::empty());
    // SAFETY: caller guarantees handler is async-signal-safe.
    let old = unsafe { sigaction(sig, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;
    Ok(old.handler())
}

fn run() -> Result<()> {
    signal_install(Signal::SIGUSR1, SigHandler::Handler(usr1_handler))?;

    // Deliver SIGUSR1 three times to show the handler stays installed.
    for _ in 0..3 {
        raise(Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("raise: {e}"))?;
    }

    println!("SIGUSR1 count={}", USR1_COUNT.load(Ordering::Relaxed));
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
