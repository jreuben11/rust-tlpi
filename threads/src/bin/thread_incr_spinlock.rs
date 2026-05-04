//! TLPI §30.3 (spinlock supplement) — Counter using `AtomicU64::fetch_add`.
//!
//! The C version uses `pthread_spinlock_t` to protect a read-modify-write on
//! a plain integer. In Rust the equivalent is a single `fetch_add` operation,
//! which is an atomic read-modify-write with no separate lock acquisition:
//! the hardware guarantees the increment is indivisible.
//!
//! `fetch_add(1, SeqCst)` models the spinlock case because it is a lock-free
//! atomic RMW — no thread ever spins or blocks, and no updates are lost.
//! The final value is exactly `2 × loops`.
//!
//! Usage: `thread_incr_spinlock [num-loops]`
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

fn main() {
    let loops: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);

    let glob = Arc::new(AtomicU64::new(0));

    let g1 = Arc::clone(&glob);
    let t1 = std::thread::spawn(move || {
        for _ in 0..loops {
            // Atomic fetch_add: hardware-guaranteed indivisible RMW.
            g1.fetch_add(1, Ordering::SeqCst);
        }
    });

    let g2 = Arc::clone(&glob);
    let t2 = std::thread::spawn(move || {
        for _ in 0..loops {
            g2.fetch_add(1, Ordering::SeqCst);
        }
    });

    t1.join().expect("thread 1 panicked");
    t2.join().expect("thread 2 panicked");

    println!("glob = {}", glob.load(Ordering::SeqCst));
}
