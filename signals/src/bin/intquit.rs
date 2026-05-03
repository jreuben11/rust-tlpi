use std::sync::atomic::{AtomicU32, Ordering};

/// TLPI §20.3 — `SIGINT` and `SIGQUIT` handlers.
///
/// `SIGINT` (Ctrl-C): normally terminates; we catch and count it.
/// `SIGQUIT` (Ctrl-\\): normally terminates with core dump; we catch it.
///
/// Self-sends both signals to demonstrate, then exits cleanly.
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
            SaFlags::empty(),
            SigSet::empty(),
        );
        // SAFETY: handlers only call async-signal-safe write(2) and atomics.
        unsafe { sigaction(sig, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))
    };

    install(Signal::SIGINT, int_handler)?;
    install(Signal::SIGQUIT, quit_handler)?;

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
