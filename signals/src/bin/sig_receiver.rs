//! TLPI §20.9 — Count incoming signals; exit on SIGTERM.
//!
//! A companion to `t_kill` and other signal-sending programs.  This receiver
//! demonstrates the two common patterns for waiting for signals in a loop:
//! - **sleep-secs mode**: sleep for N seconds (kernel delivers signals via
//!   `sigsuspend`/`nanosleep` interruption) then print the count; useful when
//!   the sender will finish before the timer expires.
//! - **pause loop**: call `pause(2)` which suspends until any signal arrives,
//!   then re-check the `GOT_TERM` flag — avoids busy-waiting.
//!
//! Key concept: because signal delivery is asynchronous, the counter uses
//! `AtomicU32` with `Ordering::Relaxed`; the signal handler writes it and main
//! reads it with no ordering relationship needed — the read happens *after* the
//! sleep/pause unblocking.
//!
//! Key syscalls: `sigaction(2)`, `pause(2)`, `kill(2)`.
//!
//! Usage: `sig_receiver [sleep-secs]`
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::pause;

static USR1_COUNT: AtomicU32 = AtomicU32::new(0);
static GOT_TERM: AtomicBool = AtomicBool::new(false);

extern "C" fn usr1_handler(_: libc::c_int) {
    USR1_COUNT.fetch_add(1, Ordering::Relaxed);
}

extern "C" fn term_handler(_: libc::c_int) {
    GOT_TERM.store(true, Ordering::Relaxed);
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let sleep_secs: u64 = if args.len() > 1 {
        args[1]
            .parse()
            .map_err(|_| anyhow::anyhow!("sleep-secs must be a non-negative integer"))?
    } else {
        0
    };

    let sa_usr1 = SigAction::new(
        SigHandler::Handler(usr1_handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    let sa_term = SigAction::new(
        SigHandler::Handler(term_handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handlers only do atomic stores — no allocation, no I/O.
    unsafe { sigaction(Signal::SIGUSR1, &sa_usr1) }
        .map_err(|e| anyhow::anyhow!("sigaction SIGUSR1: {e}"))?;
    unsafe { sigaction(Signal::SIGTERM, &sa_term) }
        .map_err(|e| anyhow::anyhow!("sigaction SIGTERM: {e}"))?;

    println!(
        "PID {} awaiting signals (sleep={sleep_secs}s)…",
        std::process::id()
    );

    if sleep_secs > 0 {
        // Simple timed wait: sleep the requested duration; SIGUSR1 interrupts
        // the sleep but the count is updated atomically by the handler, so no
        // signals are lost regardless of when they arrive.
        std::thread::sleep(std::time::Duration::from_secs(sleep_secs));
    } else {
        // pause(2) atomically suspends the process until any unblocked signal
        // arrives; it always returns -1/EINTR.  We re-check the flag each time
        // to handle spurious wakeups and ensure we see the final SIGTERM.
        while !GOT_TERM.load(Ordering::Relaxed) {
            // pause(2) suspends until any signal arrives; always returns with EINTR.
            pause();
        }
    }

    println!(
        "Received {} SIGUSR1 signal(s)",
        USR1_COUNT.load(Ordering::Relaxed)
    );
    Ok(())
}
