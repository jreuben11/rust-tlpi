//! TLPI §22.10 — `sigwaitinfo(2)`: synchronously wait for a signal.
//!
//! `sigwaitinfo(2)` (and its timeout variant `sigtimedwait(2)`) are the
//! preferred way to *synchronously* consume signals without a handler.
//! Unlike `sigsuspend`, the signal is removed from the pending set and its
//! metadata (sender PID, UID, `si_value` for RT signals) is returned in a
//! `siginfo_t` struct.  No handler is called — the signal is consumed by the
//! `sigwaitinfo` call itself.
//!
//! Correct usage: block the target signal first (same as for `signalfd`);
//! otherwise the default action or handler fires before `sigwaitinfo` can run.
//!
//! Key syscalls: `sigprocmask(2)`, `sigwaitinfo(2)`, `raise(3)`.
use anyhow::Result;
use nix::sys::signal::{Signal, raise};

fn main() -> Result<()> {
    // Block SIGUSR1 so the self-send is pending until sigwaitinfo collects it.
    let mut mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&raw mut mask);
        libc::sigaddset(&raw mut mask, libc::SIGUSR1);
        // SIG_BLOCK adds SIGUSR1 to the thread's signal mask; subsequent kills
        // go to the pending set rather than triggering the default action.
        libc::sigprocmask(libc::SIG_BLOCK, &raw const mask, std::ptr::null_mut());
    }

    println!("SIGUSR1 blocked; self-sending…");
    // raise with blocked SIGUSR1: the signal is queued as pending.
    raise(Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("raise: {e}"))?;

    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    // sigwaitinfo blocks until a signal in `mask` is pending, atomically dequeues
    // it, fills `info`, and returns the signal number.  Returns -1 only if
    // interrupted by a signal NOT in `mask` (EINTR).
    let signo = unsafe { libc::sigwaitinfo(&raw const mask, &raw mut info) };
    if signo == -1 {
        return Err(anyhow::anyhow!(
            "sigwaitinfo: {}",
            std::io::Error::last_os_error()
        ));
    }
    // si_pid() gives the PID of the sender — for a self-send that is our own PID.
    println!("sigwaitinfo returned signal {signo} (si_pid={})", unsafe {
        info.si_pid()
    });
    Ok(())
}
