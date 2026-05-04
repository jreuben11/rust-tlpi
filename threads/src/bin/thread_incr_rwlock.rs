//! TLPI §30.3 — Counter protected by `RwLock<u64>`.
//!
//! Demonstrates `RwLock` as an alternative to `Mutex` when many readers and
//! few writers are expected. Here two writer threads each increment the counter
//! `loops` times under a write lock. Because writes are exclusive, no updates
//! are lost and the final value is exactly `2 × loops`.
//!
//! Compare with `thread_incr_mutex` (same correctness, different primitive).
//!
//! Usage: `thread_incr_rwlock [num-loops]`
use std::sync::{Arc, RwLock};

fn main() {
    let loops: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);

    let glob = Arc::new(RwLock::new(0u64));

    let g1 = Arc::clone(&glob);
    let t1 = std::thread::spawn(move || {
        for _ in 0..loops {
            *g1.write().unwrap() += 1;
        }
    });

    let g2 = Arc::clone(&glob);
    let t2 = std::thread::spawn(move || {
        for _ in 0..loops {
            *g2.write().unwrap() += 1;
        }
    });

    t1.join().expect("thread 1 panicked");
    t2.join().expect("thread 2 panicked");

    println!("glob = {}", *glob.read().unwrap());
}
