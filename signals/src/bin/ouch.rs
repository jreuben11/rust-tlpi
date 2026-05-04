//! TLPI §20.3 — Basic `sigaction(2)` signal handler.
//!
//! Shows the three dispositions a process can assign to any catchable signal:
//! 1. **Custom handler** (`SigHandler::Handler`): runs user code on delivery.
//! 2. **Ignore** (`SigHandler::SigIgn`): the kernel silently discards the signal.
//! 3. **Default** (`SigHandler::SigDfl`): restore kernel's built-in action
//!    (for SIGINT that is process termination).
//!
//! Note: SIGKILL and SIGSTOP can never be caught or ignored — the kernel
//! enforces this regardless of what disposition is installed.
//!
//! Key syscalls: `sigaction(2)`, `kill(2)`, `getpid(2)`.
use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};

extern "C" fn sigint_handler(_: libc::c_int) {
    const MSG: &[u8] = b"Caught SIGINT\n";
    // SAFETY: write(2) is async-signal-safe.
    unsafe { libc::write(1, MSG.as_ptr().cast(), MSG.len()) };
}

fn main() -> Result<()> {
    let handler_sa = SigAction::new(
        SigHandler::Handler(sigint_handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: sigint_handler only calls async-signal-safe write(2).
    unsafe { sigaction(Signal::SIGINT, &handler_sa) }
        .map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    println!("Sending SIGINT (handler installed)...");
    // SAFETY: getpid() and kill() are always safe.
    // kill(getpid(), SIGINT): self-delivery; handler runs before kill returns.
    unsafe { libc::kill(libc::getpid(), libc::SIGINT) };

    // SIG_IGN tells the kernel to discard the signal without any notification.
    // Unlike a handler, SIG_IGN survives across exec() (SIG_DFL is restored by exec).
    let ignore_sa = SigAction::new(SigHandler::SigIgn, SaFlags::empty(), SigSet::empty());
    unsafe { sigaction(Signal::SIGINT, &ignore_sa) }
        .map_err(|e| anyhow::anyhow!("sigaction(SIG_IGN): {e}"))?;
    println!("Sending SIGINT (ignored)...");
    // This kill returns immediately; no handler runs and no termination occurs.
    unsafe { libc::kill(libc::getpid(), libc::SIGINT) };

    // SIG_DFL restores the kernel's built-in behaviour for this signal.
    // We deliberately do NOT send SIGINT after restoring SIG_DFL to avoid
    // terminating the process and confusing the demo output.
    let default_sa = SigAction::new(SigHandler::SigDfl, SaFlags::empty(), SigSet::empty());
    unsafe { sigaction(Signal::SIGINT, &default_sa) }
        .map_err(|e| anyhow::anyhow!("sigaction(SIG_DFL): {e}"))?;

    println!("Signal demo complete");
    Ok(())
}
