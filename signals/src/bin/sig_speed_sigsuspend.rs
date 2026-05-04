//! TLPI §20.14 — Round-trip signal latency benchmark (`sig_speed_sigsuspend`).
//!
//! Forks a parent and child.  The parent and child ping-pong `SIGUSR1` and
//! `SIGUSR2` using `sigsuspend(2)` for synchronised waiting.  Measures the
//! total time for `num-sigs` round trips.
//!
//! Usage: `sig_speed_sigsuspend [num-sigs]`  (default 100000)
use std::time::Instant;

use anyhow::Result;
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, kill, sigaction, sigprocmask,
};
use nix::sys::wait::waitpid;
use nix::unistd::{ForkResult, Pid, fork};

static mut GOT_SIGNAL: bool = false;

extern "C" fn handler(_sig: i32) {
    // SAFETY: write_volatile avoids static_mut_refs; only flag set in handler.
    unsafe { std::ptr::write_volatile(std::ptr::addr_of_mut!(GOT_SIGNAL), true) };
}

fn install_handler(sig: Signal) -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler is async-signal-safe (volatile write only).
    unsafe { sigaction(sig, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;
    Ok(())
}

/// Atomically suspend until `wait_for` is unblocked, then block it again.
fn sigsuspend_for(wait_for: Signal) -> Result<()> {
    let mut wait_mask = SigSet::all();
    wait_mask.remove(wait_for);
    wait_mask
        .suspend()
        .map_err(|e| anyhow::anyhow!("sigsuspend: {e}"))?;
    Ok(())
}

fn run() -> Result<()> {
    let num_sigs: u32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000);

    install_handler(Signal::SIGUSR1)?;
    install_handler(Signal::SIGUSR2)?;

    // Block both signals before fork so they can be unblocked selectively in sigsuspend.
    let mut block = SigSet::empty();
    block.add(Signal::SIGUSR1);
    block.add(Signal::SIGUSR2);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&block), None)
        .map_err(|e| anyhow::anyhow!("sigprocmask: {e}"))?;

    // SAFETY: fork() is safe; parent and child diverge on the return value.
    match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
        ForkResult::Child => {
            let parent = Pid::parent();
            for _ in 0..num_sigs {
                sigsuspend_for(Signal::SIGUSR1)?;
                kill(parent, Signal::SIGUSR2).map_err(|e| anyhow::anyhow!("kill SIGUSR2: {e}"))?;
            }
            // SAFETY: _exit in child after fork avoids double-flush of parent's stdio.
            unsafe { libc::_exit(0) };
        }
        ForkResult::Parent { child } => {
            let start = Instant::now();
            for _ in 0..num_sigs {
                kill(child, Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("kill SIGUSR1: {e}"))?;
                sigsuspend_for(Signal::SIGUSR2)?;
            }
            let elapsed = start.elapsed();
            waitpid(child, None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
            println!(
                "{num_sigs} round trips in {:.3}s ({:.0} signals/s)",
                elapsed.as_secs_f64(),
                f64::from(num_sigs) / elapsed.as_secs_f64()
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
