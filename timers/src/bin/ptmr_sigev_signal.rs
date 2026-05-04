//! TLPI §23.6 — POSIX timer with `SIGEV_SIGNAL` notification (`ptmr_sigev_signal`, TLPI §23.6.1).
//!
//! Creates a `CLOCK_REALTIME` timer that fires every 500ms via `SIGALRM`.
//! Handler increments a counter; main loop counts 5 expirations then exits.
//!
//! Usage: `ptmr_sigev_signal`
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};

static SIGALRM_COUNT: AtomicU32 = AtomicU32::new(0);

extern "C" fn sigalrm_handler(_sig: libc::c_int) {
    // async-signal-safe: only atomic add
    SIGALRM_COUNT.fetch_add(1, Ordering::Relaxed);
}

fn main() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigalrm_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigalrm_handler is async-signal-safe; SA_RESTART is appropriate here.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    let mut evp: libc::sigevent = unsafe { std::mem::zeroed() };
    evp.sigev_notify = libc::SIGEV_SIGNAL;
    evp.sigev_signo = libc::SIGALRM;

    let mut tid: libc::timer_t = std::ptr::null_mut();
    // SAFETY: evp and tid are valid; CLOCK_REALTIME is a valid clockid.
    let ret = unsafe { libc::timer_create(libc::CLOCK_REALTIME, &raw mut evp, &raw mut tid) };
    anyhow::ensure!(
        ret == 0,
        "timer_create: {}",
        std::io::Error::last_os_error()
    );

    let spec = libc::itimerspec {
        it_value: libc::timespec {
            tv_sec: 0,
            tv_nsec: 500_000_000, // 500ms initial
        },
        it_interval: libc::timespec {
            tv_sec: 0,
            tv_nsec: 500_000_000, // 500ms period
        },
    };
    // SAFETY: tid is a valid timer_t; spec is a valid itimerspec; flags=0 means relative.
    let ret = unsafe { libc::timer_settime(tid, 0, &raw const spec, std::ptr::null_mut()) };
    anyhow::ensure!(
        ret == 0,
        "timer_settime: {}",
        std::io::Error::last_os_error()
    );

    println!("POSIX SIGEV_SIGNAL timer armed (500ms interval); waiting for 5 expirations...");

    while SIGALRM_COUNT.load(Ordering::Relaxed) < 5 {
        // SAFETY: pause() suspends until a signal arrives; always safe.
        unsafe { libc::pause() };
    }

    println!(
        "Received {} SIGALRM expirations",
        SIGALRM_COUNT.load(Ordering::Relaxed)
    );

    // SAFETY: tid is a valid timer_t created by timer_create above.
    unsafe { libc::timer_delete(tid) };

    Ok(())
}
