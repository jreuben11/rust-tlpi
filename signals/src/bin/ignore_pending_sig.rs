//! TLPI §20.11 — Effect of ignoring a pending signal (`ignore_pending_sig`).
//!
//! Blocks `SIGUSR1`, sends it to ourselves (it becomes pending), changes the
//! disposition to `SIG_IGN`, then unblocks it.  The pending signal is silently
//! discarded because the disposition was set to `SIG_IGN` before delivery.
//!
//! Usage: `ignore_pending_sig`
use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, kill, sigaction, sigprocmask,
};
use nix::unistd::Pid;

extern "C" fn usr1_handler(_sig: i32) {
    // This handler should never be reached if SIG_IGN takes effect before unblocking.
    println!("SIGUSR1 handler was called (unexpected)");
}

fn run() -> Result<()> {
    // Install a real handler first so we can confirm SIG_IGN overrides it.
    let sa = SigAction::new(
        SigHandler::Handler(usr1_handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler is a simple print — not strictly async-signal-safe, but fine for demo.
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    // Block SIGUSR1.
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask block: {e}"))?;

    // Send SIGUSR1 to ourselves; it is queued as pending.
    kill(Pid::this(), Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("kill: {e}"))?;
    println!("Sent SIGUSR1 to self; signal is now pending (blocked)");

    // Change disposition to SIG_IGN while the signal is still blocked.
    let sa_ign = SigAction::new(SigHandler::SigIgn, SaFlags::empty(), SigSet::empty());
    // SAFETY: SigIgn is always safe.
    unsafe { sigaction(Signal::SIGUSR1, &sa_ign) }
        .map_err(|e| anyhow::anyhow!("sigaction SIG_IGN: {e}"))?;
    println!("Changed SIGUSR1 disposition to SIG_IGN while signal is pending");

    // Unblock SIGUSR1 — the pending signal is discarded.
    sigprocmask(SigmaskHow::SIG_UNBLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask unblock: {e}"))?;

    println!("Unblocked SIGUSR1 — pending signal was discarded (SIG_IGN)");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
