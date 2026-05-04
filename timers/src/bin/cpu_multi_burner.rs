//! TLPI §23 — multi-process CPU burner (`cpu_multi_burner`).
//!
//! Forks N child processes (default 4), each burning CPU for M seconds.
//! Waits for all children.
//!
//! Usage: `cpu_multi_burner [num-procs [seconds]]`
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::wait::waitpid;
use nix::unistd::Pid;

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn sigalrm_handler(_sig: libc::c_int) {
    // async-signal-safe: only atomic store
    STOP.store(true, Ordering::Relaxed);
}

fn burn_cpu(secs: u64) -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigalrm_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigalrm_handler is async-signal-safe; SA_RESTART is appropriate here.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    #[allow(clippy::cast_possible_truncation)] // secs is capped to 5; fits u32
    unsafe {
        libc::alarm(secs as libc::c_uint)
    };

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
    let secs: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5).min(5);

    println!("Forking {num_procs} child processes to burn CPU for {secs}s each...");

    for _ in 0..num_procs {
        // SAFETY: fork() is safe to call; child and parent diverge after the return value check.
        let pid = unsafe { libc::fork() };
        anyhow::ensure!(pid >= 0, "fork: {}", std::io::Error::last_os_error());

        if pid == 0 {
            // Child process
            if let Err(e) = burn_cpu(secs) {
                eprintln!("child error: {e}");
                // SAFETY: _exit is safe to call in child after fork.
                unsafe { libc::_exit(1) };
            }
            // SAFETY: _exit is safe to call in child after fork.
            unsafe { libc::_exit(0) };
        }
    }

    // Parent: wait for all children.
    for _ in 0..num_procs {
        waitpid(Pid::from_raw(-1), None).map_err(|e| anyhow::anyhow!("waitpid: {e}"))?;
    }

    println!("All children done.");
    Ok(())
}
