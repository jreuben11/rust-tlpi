//! TLPI §31.1 — One-time initialisation via `std::sync::Once`.
//!
//! `pthread_once` ensures that a function is called exactly once across all
//! threads, even if multiple threads call it concurrently. The Rust equivalent
//! is `std::sync::Once::call_once`, which provides the same guarantee.
//!
//! Two threads both call `init_func` via `INIT.call_once`: only one invocation
//! runs, demonstrating that the once-guard is thread-safe.
//!
//! Usage: `one_time_init`
use std::sync::Once;

static INIT: Once = Once::new();

fn init_func() {
    println!("Called init_func()");
}

fn main() {
    let t1 = std::thread::spawn(|| {
        // call_once guarantees init_func runs at most once across all threads.
        INIT.call_once(init_func);
        INIT.call_once(init_func);
    });

    let t2 = std::thread::spawn(|| {
        INIT.call_once(init_func);
        INIT.call_once(init_func);
    });

    t1.join().expect("thread 1 panicked");
    println!("First thread returned");
    t2.join().expect("thread 2 panicked");
    println!("Second thread returned");
}
