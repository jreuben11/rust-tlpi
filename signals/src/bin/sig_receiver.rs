//! TLPI §20.9 — Count incoming signals; exit on SIGTERM.
//!
//! Installs SIGUSR1 and SIGTERM handlers.  SIGUSR1 increments a counter;
//! SIGTERM sets a flag so `main` can exit cleanly.  Prints final count on exit.
//!
//! Usage: `sig_receiver [sleep-secs]`
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};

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
        std::thread::sleep(std::time::Duration::from_secs(sleep_secs));
    } else {
        // Spin until SIGTERM arrives.
        while !GOT_TERM.load(Ordering::Relaxed) {
            // SAFETY: pause() is async-signal-safe.
            unsafe { libc::pause() };
        }
    }

    println!(
        "Received {} SIGUSR1 signal(s)",
        USR1_COUNT.load(Ordering::Relaxed)
    );
    Ok(())
}
