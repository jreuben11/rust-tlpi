//! TLPI §29.2 — Create a detached thread via `thread::Builder`.
//!
//! In pthreads, `pthread_attr_setdetachstate(PTHREAD_CREATE_DETACHED)` means
//! the thread's resources are released automatically on exit without needing
//! `pthread_join`. In Rust, dropping a `JoinHandle` without calling `join`
//! achieves the same effect: the thread runs to completion independently.
//!
//! This demo spawns a named thread, immediately drops the handle (detach),
//! and lets the thread report its own completion. The main thread briefly
//! waits so the output is visible before the process exits.
//!
//! Usage: `detached_attrib`
use std::time::Duration;

fn main() {
    let handle = std::thread::Builder::new()
        .name("detached".into())
        .spawn(|| {
            std::thread::sleep(Duration::from_millis(10));
            println!("[thread] running detached, then exiting");
        })
        .expect("failed to spawn thread");

    // Dropping the JoinHandle without joining detaches the thread.
    drop(handle);
    println!("[main]   handle dropped (thread detached)");

    // Allow the detached thread time to finish before the process exits.
    std::thread::sleep(Duration::from_millis(50));
    println!("[main]   exiting");
}
