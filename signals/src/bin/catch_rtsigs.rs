//! TLPI §22.8 — Real-time signals: `SIGRTMIN`…`SIGRTMAX`.
//!
//! Installs a single handler for `SIGRTMIN` and `SIGRTMIN+1`, self-sends three
//! of each (demonstrating queuing), then prints the delivery counts.
//!
//! `nix::Signal` does not cover dynamic RT signal numbers so we use
//! `libc::sigaction` directly for these two handlers.
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;

static RTMIN_COUNT: AtomicU32 = AtomicU32::new(0);
static RTMIN1_COUNT: AtomicU32 = AtomicU32::new(0);
const RTMIN_MSG: &[u8] = b"Caught SIGRTMIN\n";
const RTMIN1_MSG: &[u8] = b"Caught SIGRTMIN+1\n";

extern "C" fn rt_handler(sig: libc::c_int) {
    if sig == libc::SIGRTMIN() {
        RTMIN_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: write(2) is async-signal-safe.
        unsafe { libc::write(1, RTMIN_MSG.as_ptr().cast(), RTMIN_MSG.len()) };
    } else {
        RTMIN1_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: write(2) is async-signal-safe.
        unsafe { libc::write(1, RTMIN1_MSG.as_ptr().cast(), RTMIN1_MSG.len()) };
    }
}

fn install_rt_handler(signo: libc::c_int) -> Result<()> {
    let mut sa: libc::sigaction = unsafe { std::mem::zeroed() };
    // Cast via *const () to avoid direct fn-item-to-integer lint; SA_SIGINFO not set
    // so the kernel uses the 1-arg calling convention.
    sa.sa_sigaction = rt_handler as *const () as libc::sighandler_t;
    // SAFETY: sa is fully initialised; sigaction is always safe to call.
    let rc = unsafe {
        libc::sigemptyset(&raw mut sa.sa_mask);
        libc::sigaction(signo, &raw const sa, std::ptr::null_mut())
    };
    anyhow::ensure!(
        rc == 0,
        "sigaction({}): {}",
        signo,
        std::io::Error::last_os_error()
    );
    Ok(())
}

fn main() -> Result<()> {
    install_rt_handler(libc::SIGRTMIN())?;
    install_rt_handler(libc::SIGRTMIN() + 1)?;

    // Self-send three of each — real-time signals queue (unlike standard signals).
    for _ in 0..3 {
        // SAFETY: kill/getpid always safe.
        unsafe { libc::kill(libc::getpid(), libc::SIGRTMIN()) };
        unsafe { libc::kill(libc::getpid(), libc::SIGRTMIN() + 1) };
    }

    println!(
        "SIGRTMIN={} SIGRTMIN+1={}",
        RTMIN_COUNT.load(Ordering::Relaxed),
        RTMIN1_COUNT.load(Ordering::Relaxed)
    );
    Ok(())
}
