//! TLPI §23 — multi-process CPU burner (`cpu_multi_burner`).
//!
//! Demonstrates using `fork(2)` to create N processes each burning CPU, useful
//! for testing interval timers and process CPU accounting under load.
//!
//! Each child process: installs SIGALRM handler, arms `alarm(secs)`, burns CPU.
//! The parent waits for all children with `waitpid(-1, ...)`.
//!
//! `_exit(0)` is used in child processes instead of `exit()` to avoid flushing
//! the parent's stdio buffers that were copied into the child by `fork(2)`.
//! This is a critical correctness rule for any code that forks.
//!
//! Key syscalls: `fork(2)`, `alarm(2)`, `waitpid(2)`.
//!
//! Usage: `cpu_multi_burner [num-procs [seconds]]`
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::wait::waitpid;
use nix::unistd::{ForkResult, Pid, alarm, fork};

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn sigalrm_handler(_sig: i32) {
    // async-signal-safe: only atomic store
    STOP.store(true, Ordering::Relaxed);
}

fn burn_cpu(secs: u32) -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigalrm_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigalrm_handler is async-signal-safe; SA_RESTART is appropriate here.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    alarm::set(secs); // previous alarm discarded; secs ≤ 5

    let start = Instant::now();
    let mut counter: u64 = 0;
    loop {
        if STOP.load(Ordering::Relaxed) {
            break;
        }
        counter = counter.wrapping_add(1);
    }

    let pid = std::process::id();
    println!(
        "PID {pid}: elapsed={:.3}s  iterations={}",
        start.elapsed().as_secs_f64(),
        counter
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let num_procs: u32 = args
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4)
        .min(32);
    let secs: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5).min(5);

    println!("Forking {num_procs} child processes to burn CPU for {secs}s each...");

    for _ in 0..num_procs {
        // SAFETY: fork() is safe to call; child and parent diverge on return value.
        match unsafe { fork() }.map_err(|e| anyhow::anyhow!("fork: {e}"))? {
            ForkResult::Child => {
                if let Err(e) = burn_cpu(secs) {
                    eprintln!("child error: {e}");
                    // SAFETY: _exit in child after fork avoids double-flush of parent's stdio.
                    unsafe { libc::_exit(1) };
                }
                // SAFETY: _exit in child after fork avoids double-flush of parent's stdio.
                unsafe { libc::_exit(0) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    for _ in 0..num_procs {
        waitpid(Pid::from_raw(-1), None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
    }

    println!("All children done.");
    Ok(())
}
