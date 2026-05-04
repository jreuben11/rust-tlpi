//! TLPI §30.1 — Synchronized counter via `Mutex<u64>`.
//!
//! Two threads each increment a shared counter `loops` times, protected by
//! a `Mutex`. Because every read-modify-write happens under the lock, no
//! updates are lost and the final value is exactly `2 × loops`.
//!
//! Compare with `thread_incr` (no sync — lost updates) and
//! `thread_incr_spinlock` (atomic RMW — no explicit lock).
//!
//! Usage: `thread_incr_mutex [num-loops]`
use std::sync::{Arc, Mutex};

fn main() {
    let loops: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);

    let glob = Arc::new(Mutex::new(0u64));

    let g1 = Arc::clone(&glob);
    let t1 = std::thread::spawn(move || {
        for _ in 0..loops {
            *g1.lock().unwrap() += 1;
        }
    });

    let g2 = Arc::clone(&glob);
    let t2 = std::thread::spawn(move || {
        for _ in 0..loops {
            *g2.lock().unwrap() += 1;
        }
    });

    t1.join().expect("thread 1 panicked");
    t2.join().expect("thread 2 panicked");

    println!("glob = {}", *glob.lock().unwrap());
}
