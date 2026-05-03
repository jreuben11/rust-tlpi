use std::sync::atomic::{AtomicU32, Ordering};

/// TLPI §23.1 — `setitimer(2)` `ITIMER_REAL` / `SIGALRM`.
///
/// Arms a real-time interval timer to deliver `SIGALRM` every 200ms.
/// The handler increments a counter; the main loop waits with `pause(2)`.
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
        it_interval: libc::timeval {
            tv_sec: 0,
            tv_usec: 200_000,
        },
        it_value: libc::timeval {
            tv_sec: 0,
            tv_usec: 200_000,
        },
    };
    // SAFETY: itimer is a valid itimerval; ITIMER_REAL is a valid constant.
    let ret =
        unsafe { libc::setitimer(libc::ITIMER_REAL, &raw const itimer, std::ptr::null_mut()) };
    anyhow::ensure!(ret == 0, "setitimer: {}", std::io::Error::last_os_error());

    println!("ITIMER_REAL armed (200ms interval); waiting for 5 expirations...");

    while SIGALRM_COUNT.load(Ordering::Relaxed) < 5 {
        // SAFETY: pause() suspends until a signal arrives; always safe.
        unsafe { libc::pause() };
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
