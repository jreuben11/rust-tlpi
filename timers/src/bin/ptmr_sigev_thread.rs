//! TLPI §23.6 — POSIX timer with `SIGEV_THREAD` notification (`ptmr_sigev_thread`, TLPI §23.6.2).
//!
//! Creates a timer that fires every 500ms; the kernel spawns a new thread to run the
//! notification function on each expiration. Counts 5 expirations then exits.
//!
//! Usage: `ptmr_sigev_thread`
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::Result;

static EXPIRY_COUNT: AtomicU32 = AtomicU32::new(0);

extern "C" fn timer_notify_fn(_val: libc::sigval) {
    // async-signal-safe: only atomic add
    EXPIRY_COUNT.fetch_add(1, Ordering::Relaxed);
}

fn main() -> Result<()> {
    let mut evp: libc::sigevent = unsafe { std::mem::zeroed() };
    evp.sigev_notify = libc::SIGEV_THREAD;

    // SAFETY: on x86_64 Linux, sigev_notify_function is at offset 16 of sigevent,
    // immediately after sigev_value(8) + sigev_signo(4) + sigev_notify(4).
    // cast_ptr_alignment: intentional byte-level struct reinterpretation; alignment is
    // guaranteed by the x86_64 ABI layout of struct sigevent.
    #[allow(clippy::cast_ptr_alignment)]
    unsafe {
        let p = std::ptr::addr_of_mut!(evp).cast::<u8>();
        let fn_slot = p.add(16).cast::<Option<extern "C" fn(libc::sigval)>>();
        *fn_slot = Some(timer_notify_fn);
    }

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

    println!("POSIX SIGEV_THREAD timer armed (500ms interval); waiting for 5 expirations...");

    while EXPIRY_COUNT.load(Ordering::Relaxed) < 5 {
        thread::sleep(Duration::from_millis(100));
    }

    println!(
        "Thread-notified timer expired {} times",
        EXPIRY_COUNT.load(Ordering::Relaxed)
    );

    // SAFETY: tid is a valid timer_t created by timer_create above.
    unsafe { libc::timer_delete(tid) };

    Ok(())
}
