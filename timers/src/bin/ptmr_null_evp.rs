//! TLPI §23.6 — POSIX timer with `SIGEV_NONE` — poll with `timer_gettime` (`ptmr_null_evp`, TLPI §23.6.3).
//!
//! Creates a one-shot 1-second timer with `SIGEV_NONE` (no notification signal).
//! Polls `timer_gettime` every 100ms to detect expiry.
//!
//! Usage: `ptmr_null_evp`
use std::thread;
use std::time::Duration;

use anyhow::Result;

fn main() -> Result<()> {
    let mut evp: libc::sigevent = unsafe { std::mem::zeroed() };
    evp.sigev_notify = libc::SIGEV_NONE;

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
            tv_sec: 1,
            tv_nsec: 0,
        }, // one-shot: 1 second
        it_interval: libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        }, // no repeat
    };
    // SAFETY: tid is a valid timer_t; spec is a valid itimerspec; flags=0 means relative.
    let ret = unsafe { libc::timer_settime(tid, 0, &raw const spec, std::ptr::null_mut()) };
    anyhow::ensure!(
        ret == 0,
        "timer_settime: {}",
        std::io::Error::last_os_error()
    );

    println!("POSIX SIGEV_NONE timer armed (1s one-shot); polling with timer_gettime...");

    loop {
        let mut curr: libc::itimerspec = unsafe { std::mem::zeroed() };
        // SAFETY: tid is a valid timer_t; curr is a valid itimerspec output buffer.
        let ret = unsafe { libc::timer_gettime(tid, &raw mut curr) };
        anyhow::ensure!(
            ret == 0,
            "timer_gettime: {}",
            std::io::Error::last_os_error()
        );

        if curr.it_value.tv_sec == 0 && curr.it_value.tv_nsec == 0 {
            println!("Timer expired");
            break;
        }

        println!(
            "Time remaining: {}.{:09}s",
            curr.it_value.tv_sec, curr.it_value.tv_nsec
        );
        thread::sleep(Duration::from_millis(100));
    }

    // SAFETY: tid is a valid timer_t created by timer_create above.
    unsafe { libc::timer_delete(tid) };

    Ok(())
}
