//! TLPI §22.11 — `signalfd(2)`: receive signals via a file descriptor.
//!
//! Creates a `signalfd` for `SIGUSR1`, blocks the signal, self-sends it, then
//! reads the `signalfd_siginfo` struct from the fd using `nix::sys::signalfd::SignalFd`.
use anyhow::Result;
use nix::sys::signal::{SigSet, SigmaskHow, Signal, kill, sigprocmask};
use nix::sys::signalfd::{SfdFlags, SignalFd};
use nix::unistd::Pid;

fn main() -> Result<()> {
    // Block SIGUSR1 before creating signalfd so the default action never fires.
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    let sfd = SignalFd::with_flags(&mask, SfdFlags::SFD_CLOEXEC)
        .map_err(|e| anyhow::anyhow!("signalfd: {e}"))?;

    println!("signalfd created; self-sending SIGUSR1…");
    kill(Pid::this(), Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("kill: {e}"))?;

    let info = sfd
        .read_signal()
        .map_err(|e| anyhow::anyhow!("read_signal: {e}"))?
        .ok_or_else(|| anyhow::anyhow!("signalfd returned no data"))?;

    println!(
        "Read signal {} from signalfd (ssi_pid={})",
        info.ssi_signo, info.ssi_pid
    );
    Ok(())
}
