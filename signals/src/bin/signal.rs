//! TLPI §20.13 — `signal(2)` vs `sigaction(2)` portability (`signal`).
//!
//! Demonstrates that `signal(2)` has non-portable semantics across Unix variants.
//! On Linux/glibc, `signal()` maps to `sigaction` with `SA_RESETHAND`; the handler
//! is reset to `SIG_DFL` after delivery (one-shot behaviour).  `sigaction(2)` is
//! always portable.  Use `sigaction` in production code.
//!
//! Usage: `signal`
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction, signal};

static GOT_SIGNAL: AtomicBool = AtomicBool::new(false);

extern "C" fn handler(_sig: i32) {
    GOT_SIGNAL.store(true, Ordering::Relaxed);
}

fn run() -> Result<()> {
    // --- Demo 1: signal() API ---
    GOT_SIGNAL.store(false, Ordering::Relaxed);
    // SAFETY: handler only performs an atomic store, which is async-signal-safe.
    let old = unsafe { signal(Signal::SIGUSR1, SigHandler::Handler(handler)) }
        .map_err(|e| anyhow::anyhow!("signal: {e}"))?;
    raise(Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("raise: {e}"))?;
    println!(
        "signal() demo: SIGUSR1 caught={} (previous handler={old:?})",
        GOT_SIGNAL.load(Ordering::Relaxed)
    );

    // --- Demo 2: sigaction() API (recommended) ---
    GOT_SIGNAL.store(false, Ordering::Relaxed);
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: handler only performs an atomic store; SA_RESTART keeps it installed.
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;
    raise(Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("raise: {e}"))?;
    println!(
        "sigaction() demo: SIGUSR1 caught={} (handler stays installed after delivery)",
        GOT_SIGNAL.load(Ordering::Relaxed)
    );

    println!("Use sigaction() in production; signal() has non-portable one-shot semantics.");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
