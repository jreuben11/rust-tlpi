//! TLPI §32.1 — Thread cancellation via a stop flag.
//!
//! POSIX `pthread_cancel` interrupts a thread at the next cancellation point.
//! Rust has no equivalent mechanism; the idiomatic replacement is a shared
//! `Arc<AtomicBool>` stop flag that the worker thread checks in its loop.
//!
//! The main thread lets the worker run for 50 ms, then sets the stop flag.
//! The worker prints a loop counter each iteration and exits when it sees
//! the flag set.
//!
//! Usage: `thread_cancel`
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn main() {
    let stop = Arc::new(AtomicBool::new(false));

    let stop_clone = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        println!("New thread started");
        let mut j = 1u64;
        loop {
            if stop_clone.load(Ordering::Relaxed) {
                break;
            }
            println!("Loop {j}");
            j += 1;
            std::thread::sleep(Duration::from_millis(5));
        }
        println!("Thread stopped by flag");
    });

    std::thread::sleep(Duration::from_millis(50));
    stop.store(true, Ordering::Relaxed);

    handle.join().expect("thread panicked");
    println!("Thread was stopped");
}
