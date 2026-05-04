//! TLPI §30.1 — Unsynchronized shared counter: demonstrate lost updates.
//!
//! Two threads increment a shared counter using a non-atomic read-modify-write:
//! `load` then `store`. Because no lock or CAS guards the gap between them,
//! another thread can write between the load and the store, causing updates
//! to be lost. The final value is typically less than `2 × loops`.
//!
//! The C original uses `volatile int` to prevent register-caching; here
//! `AtomicU64` with `Relaxed` ordering prevents UB while keeping the load
//! and store as logically separate (non-atomic) operations.
//!
//! Usage: `thread_incr [num-loops]`
use std::sync::atomic::{AtomicU64, Ordering};

static GLOB: AtomicU64 = AtomicU64::new(0);

fn thread_func(loops: u64) {
    for _ in 0..loops {
        // Non-atomic RMW: another thread may write GLOB between load and store.
        let loc = GLOB.load(Ordering::Relaxed);
        GLOB.store(loc + 1, Ordering::Relaxed);
    }
}

fn main() {
    let loops: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000_000);

    let t1 = std::thread::spawn(move || thread_func(loops));
    let t2 = std::thread::spawn(move || thread_func(loops));
    t1.join().expect("thread 1 panicked");
    t2.join().expect("thread 2 panicked");

    println!("glob = {}", GLOB.load(Ordering::SeqCst));
}
