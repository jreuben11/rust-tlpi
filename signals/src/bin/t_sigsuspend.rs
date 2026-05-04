//! TLPI §22.9 — `sigsuspend(2)`: atomically unblock + wait for a signal.
//!
//! The classic signal-wait idiom using a loop over `sigprocmask` + `pause`
//! has a race condition: a signal arriving between the unblock and the pause
//! is lost.  `sigsuspend(2)` solves this by atomically replacing the signal
//! mask and suspending, guaranteed by the kernel to be a single atomic step.
//!
//! Steps in this example:
//! 1. Install a handler for SIGUSR1.
//! 2. Block SIGUSR1 with `sigprocmask` (so self-send goes to pending set).
//! 3. Self-send SIGUSR1 — it stays pending.
//! 4. Call `sigsuspend` with an empty mask — this atomically unblocks SIGUSR1
//!    and suspends; the kernel immediately delivers the pending signal and runs
//!    the handler before `sigsuspend` returns with EINTR.
//!
//! Key syscalls: `sigprocmask(2)`, `sigsuspend(2)`, `kill(2)`, `sigaction(2)`.
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, kill, sigaction, sigprocmask,
};
use nix::unistd::Pid;

static GOT_SIGUSR1: AtomicBool = AtomicBool::new(false);
const USR1_MSG: &[u8] = b"Caught SIGUSR1\n";

extern "C" fn usr1_handler(_: libc::c_int) {
    GOT_SIGUSR1.store(true, Ordering::Relaxed);
    // SAFETY: write(2) is async-signal-safe.
    unsafe { libc::write(1, USR1_MSG.as_ptr().cast(), USR1_MSG.len()) };
}

fn main() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(usr1_handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: usr1_handler only calls async-signal-safe write(2) and atomics.
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    // Block SIGUSR1 before self-send so it stays pending until sigsuspend.
    // We save the old mask so we can restore it afterwards.
    let mut block_mask = SigSet::empty();
    block_mask.add(Signal::SIGUSR1);
    let mut old_mask = SigSet::empty();
    sigprocmask(
        SigmaskHow::SIG_BLOCK,
        Some(&block_mask),
        Some(&mut old_mask),
    )
    .map_err(|e| anyhow::anyhow!("sigprocmask block: {e}"))?;

    println!("SIGUSR1 blocked; self-sending…");
    // kill to self: signal goes into the process's pending set because SIGUSR1 is blocked.
    kill(Pid::this(), Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("kill: {e}"))?;

    // sigsuspend atomically installs the empty mask (unblocking SIGUSR1) and suspends.
    // The kernel sees the pending SIGUSR1, runs the handler, then returns EINTR.
    // nix::SigSet::suspend wraps sigsuspend(2) and returns Ok(()) on EINTR.
    SigSet::empty()
        .suspend()
        .map_err(|e| anyhow::anyhow!("sigsuspend: {e}"))?;

    // Restore the process signal mask to what it was before we blocked SIGUSR1.
    sigprocmask(SigmaskHow::SIG_SETMASK, Some(&old_mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask restore: {e}"))?;

    println!(
        "sigsuspend returned; got_sigusr1={}",
        GOT_SIGUSR1.load(Ordering::Relaxed)
    );
    Ok(())
}
