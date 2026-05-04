//! TLPI §22.11 — `signalfd(2)`: receive signals via a file descriptor.
//!
//! `signalfd` is a Linux-specific alternative to signal handlers.  Instead of
//! a handler that runs asynchronously, the process reads from an fd to get signal
//! metadata as a structured `signalfd_siginfo` record.  This allows signals to be
//! multiplexed with other I/O using `poll`/`epoll`/`select`, eliminating the
//! async-signal-safe constraint problem entirely.
//!
//! The signal *must* be blocked first with `sigprocmask`; otherwise the kernel
//! delivers it via the normal handler/default path before `read` can consume it.
//!
//! Key syscalls: `signalfd(2)`, `sigprocmask(2)`, `kill(2)`, `read(2)`.
//! Crate: `nix::sys::signalfd::SignalFd` wraps `signalfd(2)`.
use anyhow::Result;
use nix::sys::signal::{SigSet, SigmaskHow, Signal, kill, sigprocmask};
use nix::sys::signalfd::{SfdFlags, SignalFd};
use nix::unistd::Pid;

fn main() -> Result<()> {
    // Block SIGUSR1 before creating signalfd so the default action never fires.
    // Order matters: block first, *then* create the fd — otherwise a signal
    // arriving between the sigprocmask and signalfd calls would be lost.
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    // SFD_CLOEXEC: close the fd automatically on exec(2) to avoid leaking it
    // into child processes.  The fd is valid for the lifetime of the process.
    let sfd = SignalFd::with_flags(&mask, SfdFlags::SFD_CLOEXEC)
        .map_err(|e| anyhow::anyhow!("signalfd: {e}"))?;

    println!("signalfd created; self-sending SIGUSR1…");
    // Since SIGUSR1 is blocked it goes to the pending set, not the handler.
    kill(Pid::this(), Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("kill: {e}"))?;

    // read(2) on the signalfd blocks until a signal in its mask is pending,
    // then atomically dequeues it and returns a signalfd_siginfo structure.
    // ssi_signo, ssi_pid, ssi_uid etc. mirror the fields of siginfo_t.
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
