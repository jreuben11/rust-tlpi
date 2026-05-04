//! TLPI §23.1 — `setitimer(2)` `ITIMER_REAL` / `SIGALRM`.
//!
//! `setitimer(2)` is the traditional (but still widely used) interval timer API.
//! It supports three timer types per process:
//! - `ITIMER_REAL`: counts real (wall-clock) time; delivers `SIGALRM`.
//! - `ITIMER_VIRTUAL`: counts user-mode CPU time; delivers `SIGVTALRM`.
//! - `ITIMER_PROF`: counts user+kernel CPU time; delivers `SIGPROF`.
//!
//! Each timer has an initial value (`it_value`) and a repeat interval
//! (`it_interval`).  Setting `it_value` to zero disarms the timer.
//! Only one of each type can be active per process at a time.
//!
//! The newer POSIX `timer_create(2)` API supports multiple timers with
//! nanosecond resolution and flexible notification — use it in new code.
//!
//! Key syscall: `setitimer(2)`.
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;

static SIGALRM_COUNT: AtomicU32 = AtomicU32::new(0);

extern "C" fn sigalrm_handler(_sig: libc::c_int) {
    // async-signal-safe: only atomic add
    SIGALRM_COUNT.fetch_add(1, Ordering::Relaxed);
}

fn main() -> Result<()> {
    use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};

    let sa = SigAction::new(
        SigHandler::Handler(sigalrm_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigalrm_handler is async-signal-safe; SA_RESTART is appropriate here.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    let itimer = libc::itimerval {
        // it_interval: repeat period — fires again every 200ms after the first.
        it_interval: libc::timeval {
            tv_sec: 0,
            tv_usec: 200_000,
        },
        // it_value: time to first expiry — also 200ms here.
        it_value: libc::timeval {
            tv_sec: 0,
            tv_usec: 200_000,
        },
    };
    // setitimer(ITIMER_REAL, ...) arms the real-time countdown; the previous
    // value (if any) is overwritten.  The old value is returned via the third
    // arg (null here because we don't care about any prior timer).
    // SAFETY: itimer is a valid itimerval; ITIMER_REAL is a valid constant.
    let ret =
        unsafe { libc::setitimer(libc::ITIMER_REAL, &raw const itimer, std::ptr::null_mut()) };
    anyhow::ensure!(ret == 0, "setitimer: {}", std::io::Error::last_os_error());

    println!("ITIMER_REAL armed (200ms interval); waiting for 5 expirations...");

    while SIGALRM_COUNT.load(Ordering::Relaxed) < 5 {
        // pause(2) suspends until the next SIGALRM; avoids busy-waiting.
        nix::unistd::pause();
    }

    println!(
        "Received {} SIGALRM signals",
        SIGALRM_COUNT.load(Ordering::Relaxed)
    );

    let disarm = libc::itimerval {
        it_interval: libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        },
        it_value: libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        },
    };
    // SAFETY: disarm is a valid zeroed itimerval.
    unsafe { libc::setitimer(libc::ITIMER_REAL, &raw const disarm, std::ptr::null_mut()) };

    Ok(())
}
