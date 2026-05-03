//! TLPI §22.9 — `sigsuspend(2)`: atomically unblock + wait for a signal.
//!
//! Blocks `SIGUSR1`, installs a handler, self-sends `SIGUSR1`, then uses
//! `sigsuspend` via `nix::sys::signal::SigSet::suspend` to receive it.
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
    kill(Pid::this(), Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("kill: {e}"))?;

    // sigsuspend with empty mask: atomically unblocks SIGUSR1 and waits.
    SigSet::empty()
        .suspend()
        .map_err(|e| anyhow::anyhow!("sigsuspend: {e}"))?;

    // Restore original mask.
    sigprocmask(SigmaskHow::SIG_SETMASK, Some(&old_mask), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask restore: {e}"))?;

    println!(
        "sigsuspend returned; got_sigusr1={}",
        GOT_SIGUSR1.load(Ordering::Relaxed)
    );
    Ok(())
}
