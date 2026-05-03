//! TLPI §22.9 — `sigsuspend(2)`: atomically unblock + wait for a signal.
//!
//! Blocks SIGUSR1, installs a handler, self-sends SIGUSR1, then uses
//! `sigsuspend` (which temporarily unblocks SIGUSR1 via an empty mask) to
//! receive it.  After `sigsuspend` returns the original mask is restored.
use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use std::sync::atomic::{AtomicBool, Ordering};

static GOT_SIGUSR1: AtomicBool = AtomicBool::new(false);

const USR1_MSG: &[u8] = b"Caught SIGUSR1\n";

extern "C" fn usr1_handler(_: libc::c_int) {
    GOT_SIGUSR1.store(true, Ordering::Relaxed);
    // SAFETY: write(2) is async-signal-safe.
    unsafe { libc::write(1, USR1_MSG.as_ptr().cast(), USR1_MSG.len()) };
}

fn main() -> Result<()> {
    // Install handler.
    let sa = SigAction::new(SigHandler::Handler(usr1_handler), SaFlags::empty(), SigSet::empty());
    // SAFETY: usr1_handler only calls async-signal-safe write(2) and atomics.
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    // Block SIGUSR1.
    let mut block_mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    let mut old_mask: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&raw mut block_mask);
        libc::sigaddset(&raw mut block_mask, libc::SIGUSR1);
        libc::sigprocmask(libc::SIG_BLOCK, &raw const block_mask, &raw mut old_mask);
    }

    println!("SIGUSR1 blocked; self-sending…");
    // SAFETY: kill/getpid are always safe.
    unsafe { libc::kill(libc::getpid(), libc::SIGUSR1) };

    // sigsuspend with empty mask: unblocks SIGUSR1 and sleeps until it arrives.
    let empty: libc::sigset_t = unsafe { std::mem::zeroed() };
    // SAFETY: the mask is a valid zeroed sigset_t.
    unsafe { libc::sigsuspend(&raw const empty) };

    // Restore original mask.
    unsafe { libc::sigprocmask(libc::SIG_SETMASK, &raw const old_mask, std::ptr::null_mut()) };

    println!("sigsuspend returned; got_sigusr1={}", GOT_SIGUSR1.load(Ordering::Relaxed));
    Ok(())
}
