//! TLPI §22.8 — Real-time signals: `SIGRTMIN`…`SIGRTMAX`.
//!
//! Unlike standard signals (e.g. SIGUSR1), POSIX real-time signals have two
//! key properties: (1) they are *queued* — if the same signal is pending N
//! times, it is delivered N times; (2) they are delivered in a defined order
//! (lowest-numbered first).  This program self-sends three of each RT signal
//! while the signal mask blocks them, then unblocks to see all nine deliveries.
//!
//! `nix::Signal` does not cover dynamic RT signal numbers (they are chosen at
//! runtime by glibc/musl from the SIGRTMIN pool) so we use `libc::sigaction`
//! directly.  SIGRTMIN itself must not be used by applications when glibc
//! allocates it internally; `SIGRTMIN()` is the first application-usable RT signal.
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;

static RTMIN_COUNT: AtomicU32 = AtomicU32::new(0);
static RTMIN1_COUNT: AtomicU32 = AtomicU32::new(0);
const RTMIN_MSG: &[u8] = b"Caught SIGRTMIN\n";
const RTMIN1_MSG: &[u8] = b"Caught SIGRTMIN+1\n";

extern "C" fn rt_handler(sig: libc::c_int) {
    // Signal handlers must only call async-signal-safe functions (see signal-safety(7)).
    // Atomic ops and write(2) qualify; printf/println do NOT (they use stdio locks).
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
        // sigemptyset clears the additional-signals-to-block mask; with an empty
        // mask, the handler itself may be interrupted by other signals.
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
    // Standard signals that arrive while already pending are *discarded*; RT signals
    // are queued per-occurrence, limited only by RLIMIT_SIGPENDING.  Each kill(2)
    // below will result in exactly one delivery when the signal mask permits it.
    for _ in 0..3 {
        // SAFETY: kill/getpid always safe.
        unsafe { libc::kill(libc::getpid(), libc::SIGRTMIN()) };
        unsafe { libc::kill(libc::getpid(), libc::SIGRTMIN() + 1) };
    }

    // Both counters should be 3; if this were SIGUSR1, the second and third
    // sends would be coalesced and the count would be at most 1.
    println!(
        "SIGRTMIN={} SIGRTMIN+1={}",
        RTMIN_COUNT.load(Ordering::Relaxed),
        RTMIN1_COUNT.load(Ordering::Relaxed)
    );
    Ok(())
}
