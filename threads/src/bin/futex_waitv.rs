//! TLPI (new) — `futex_waitv(2)`: wait on multiple futexes simultaneously.
//!
//! Linux 5.16 added `futex_waitv`, which blocks until any one of a set of
//! futex values changes. This models the `epoll`/`select` pattern but for
//! in-process futex synchronisation: one syscall can wait on N futexes.
//!
//! The demo allocates two `AtomicU32` futexes. A background thread increments
//! the second one after 5 ms. The main thread calls `futex_waitv` on both;
//! it wakes when futex[1] changes and prints which futex triggered.
//!
//! `futex_waitv` is Linux 5.16+; not yet wrapped by rustix or nix, so it is
//! called via `libc::syscall(SYS_futex_waitv)`.
//!
//! Usage: `futex_waitv`
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

// Kernel struct for futex_waitv(2); must match <linux/futex.h>.
#[repr(C)]
struct FutexWaitV {
    val: u64,
    uaddr: u64,
    flags: u32,
    reserved: u32,
}

const FUTEX_32: u32 = 2;
const FUTEX_WAITV_PRIVATE: u32 = FUTEX_32 | 128; // FUTEX_PRIVATE_FLAG

fn futex_waitv_call(waiters: &[FutexWaitV]) -> i64 {
    // SAFETY: waiters slice is valid for the duration of the syscall.
    unsafe {
        libc::syscall(
            libc::SYS_futex_waitv,
            waiters.as_ptr(),
            libc::c_uint::try_from(waiters.len()).expect("too many waiters"),
            0u32,                   // flags
            std::ptr::null::<()>(), // timeout (NULL = wait forever)
            libc::CLOCK_MONOTONIC,
        )
    }
}

fn main() {
    let f0 = Arc::new(AtomicU32::new(0));
    let f1 = Arc::new(AtomicU32::new(0));

    let f1_clone = Arc::clone(&f1);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(5));
        // Wake futex[1] by changing its value and issuing FUTEX_WAKE.
        f1_clone.store(1, Ordering::SeqCst);
        // SAFETY: pointer is valid and the value was just changed.
        unsafe {
            libc::syscall(
                libc::SYS_futex,
                f1_clone.as_ptr(),
                libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
                i32::MAX,
            );
        }
    });

    let waiters = [
        FutexWaitV {
            val: u64::from(f0.load(Ordering::SeqCst)),
            uaddr: f0.as_ptr() as u64,
            flags: FUTEX_WAITV_PRIVATE,
            reserved: 0,
        },
        FutexWaitV {
            val: u64::from(f1.load(Ordering::SeqCst)),
            uaddr: f1.as_ptr() as u64,
            flags: FUTEX_WAITV_PRIVATE,
            reserved: 0,
        },
    ];

    let ret = futex_waitv_call(&waiters);
    if ret < 0 {
        let err = std::io::Error::last_os_error();
        eprintln!("futex_waitv: {err}");
        std::process::exit(1);
    }

    println!("futex_waitv returned: woken by futex[{ret}]");
    println!(
        "f0={}, f1={}",
        f0.load(Ordering::SeqCst),
        f1.load(Ordering::SeqCst)
    );
}
