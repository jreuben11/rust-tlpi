//! TLPI §20.3 — `SIGINT` and `SIGQUIT` handlers.
//!
//! Demonstrates the difference between two keyboard-generated signals:
//! - `SIGINT` (Ctrl-C, signal 2): default action is process termination.
//! - `SIGQUIT` (Ctrl-\\, signal 3): default action is termination *with core dump*.
//!
//! Both are overridden here with custom handlers to show that user code can
//! intercept them.  The program self-sends each signal via `kill(getpid(), ...)`,
//! which is equivalent to a user pressing the key but works non-interactively.
//!
//! Key concept: `sigaction(2)` is preferred over the older `signal(2)` because
//! it has well-defined semantics across all POSIX systems (no implicit restoring
//! to default, consistent blocking behaviour).
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};

static INT_COUNT: AtomicU32 = AtomicU32::new(0);
static QUIT_COUNT: AtomicU32 = AtomicU32::new(0);

const INT_MSG: &[u8] = b"Caught SIGINT\n";
const QUIT_MSG: &[u8] = b"Caught SIGQUIT (would core-dump by default)\n";

extern "C" fn int_handler(_: libc::c_int) {
    INT_COUNT.fetch_add(1, Ordering::Relaxed);
    // SAFETY: write(2) is async-signal-safe.
    unsafe { libc::write(1, INT_MSG.as_ptr().cast(), INT_MSG.len()) };
}

extern "C" fn quit_handler(_: libc::c_int) {
    QUIT_COUNT.fetch_add(1, Ordering::Relaxed);
    // SAFETY: write(2) is async-signal-safe.
    unsafe { libc::write(1, QUIT_MSG.as_ptr().cast(), QUIT_MSG.len()) };
}

fn main() -> Result<()> {
    let install = |sig, handler: extern "C" fn(libc::c_int)| {
        let sa = SigAction::new(
            SigHandler::Handler(handler),
            // SaFlags::empty(): no SA_RESTART, no SA_SIGINFO, no SA_NOCLDSTOP.
            // The empty mask means other signals are not blocked during handler execution.
            SaFlags::empty(),
            SigSet::empty(),
        );
        // SAFETY: handlers only call async-signal-safe write(2) and atomics.
        unsafe { sigaction(sig, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))
    };

    install(Signal::SIGINT, int_handler)?;
    install(Signal::SIGQUIT, quit_handler)?;

    // kill(pid, sig) delivers the signal synchronously when pid == getpid():
    // the kernel marks the signal pending and the scheduler delivers it before
    // returning to userspace — so the handler runs *inside* this call on Linux.
    // SAFETY: getpid/kill are always safe.
    unsafe { libc::kill(libc::getpid(), libc::SIGINT) };
    unsafe { libc::kill(libc::getpid(), libc::SIGQUIT) };

    println!(
        "INT={} QUIT={}",
        INT_COUNT.load(Ordering::Relaxed),
        QUIT_COUNT.load(Ordering::Relaxed)
    );

    Ok(())
}
