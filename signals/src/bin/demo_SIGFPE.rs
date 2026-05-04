//! TLPI §20.3 — Install a `SIGFPE` handler and raise the signal (`demo_SIGFPE`).
//!
//! Installs a `SIGFPE` handler, then delivers `SIGFPE` via `raise(3)`.
//! The handler writes a message and calls `_exit(0)` because returning from a
//! `SIGFPE` handler re-raises the signal indefinitely.
//!
//! Usage: `demo_SIGFPE`
use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};

extern "C" fn sigfpe_handler(sig: i32) {
    let _ = sig;
    let msg = b"Caught SIGFPE - exiting via _exit\n";
    // SAFETY: write to STDOUT_FILENO is async-signal-safe.
    unsafe { libc::write(libc::STDOUT_FILENO, msg.as_ptr().cast(), msg.len()) };
    // SAFETY: _exit is async-signal-safe; returning from SIGFPE re-raises it.
    unsafe { libc::_exit(0) };
}

fn run() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigfpe_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: handler uses only async-signal-safe syscalls (write, _exit).
    unsafe { sigaction(Signal::SIGFPE, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    println!("SIGFPE handler installed; raising SIGFPE...");
    raise(Signal::SIGFPE).map_err(|e| anyhow::anyhow!("raise: {e}"))?;

    // Unreachable: sigfpe_handler calls _exit(0).
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
