/// TLPI §20.3 — Basic `sigaction(2)` signal handler.
///
/// Installs a handler for `SIGINT`, demonstrates handling vs ignoring vs
/// restoring default. Sends itself `SIGINT` to show each mode.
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
    unsafe { libc::kill(libc::getpid(), libc::SIGINT) };

    let ignore_sa = SigAction::new(SigHandler::SigIgn, SaFlags::empty(), SigSet::empty());
    unsafe { sigaction(Signal::SIGINT, &ignore_sa) }
        .map_err(|e| anyhow::anyhow!("sigaction(SIG_IGN): {e}"))?;
    println!("Sending SIGINT (ignored)...");
    unsafe { libc::kill(libc::getpid(), libc::SIGINT) };

    let default_sa = SigAction::new(SigHandler::SigDfl, SaFlags::empty(), SigSet::empty());
    unsafe { sigaction(Signal::SIGINT, &default_sa) }
        .map_err(|e| anyhow::anyhow!("sigaction(SIG_DFL): {e}"))?;

    println!("Signal demo complete");
    Ok(())
}
