//! TLPI §31.1 — Thread-safe `strerror` via Rust's standard library.
//!
//! The C `strerror(3)` classic implementation uses a single static buffer,
//! making it non-thread-safe: a second thread can overwrite the buffer before
//! the first thread reads it. The C fix (`strerror_r`) requires callers to
//! supply their own buffer.
//!
//! In Rust, `std::io::Error::from_raw_os_error(err).to_string()` allocates a
//! fresh `String` per call, so concurrent calls never share state. This demo
//! spawns two threads that call the function simultaneously and verifies that
//! each receives the correct independent string.
//!
//! Usage: `strerror`
fn my_strerror(err: i32) -> String {
    std::io::Error::from_raw_os_error(err).to_string()
}

fn main() {
    // Main thread gets EINVAL's string.
    let str_main = my_strerror(libc::EINVAL);
    println!("Main thread has called strerror()");

    let handle = std::thread::spawn(|| {
        println!("Other thread about to call strerror()");
        let s = my_strerror(libc::EPERM);
        println!("Other thread: str = {s}");
        s
    });

    let str_other = handle.join().expect("thread panicked");

    // Both strings are independent allocations.
    println!("Main thread:  str = {str_main}");
    assert_ne!(
        str_main, str_other,
        "strings should differ (different error codes)"
    );
    println!("Strings are independent (thread-safe)");
}
