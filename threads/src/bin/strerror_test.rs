//! TLPI §31.2 — Test concurrent `strerror` calls for thread-safety.
//!
//! Spawns a second thread that calls `strerror(EPERM)` while the main thread
//! holds a pointer to its own `strerror(EINVAL)` result. If `strerror` is
//! not thread-safe the second thread's write overwrites the buffer and the
//! main thread's pointer now points to "Operation not permitted" instead of
//! "Invalid argument".
//!
//! Rust's `std::io::Error::from_raw_os_error` allocates a new `String` per
//! call so the pointers are always independent and the test always passes.
//!
//! Usage: `strerror_test`
fn my_strerror(err: i32) -> String {
    std::io::Error::from_raw_os_error(err).to_string()
}

fn main() {
    let str_main = my_strerror(libc::EINVAL);
    println!("Main thread has called strerror()");

    let handle = std::thread::spawn(|| {
        println!("Other thread about to call strerror()");
        let s = my_strerror(libc::EPERM);
        println!("Other thread: str ({:p}) = {s}", s.as_ptr());
        s
    });

    let str_other = handle.join().expect("thread panicked");

    // If strerror() were not thread-safe, str_main would now == str_other.
    println!("Main thread:  str ({:p}) = {str_main}", str_main.as_ptr());

    if str_main == str_other {
        eprintln!("ERROR: strerror is NOT thread-safe (strings are equal)");
        std::process::exit(1);
    }
    println!("strerror is thread-safe: strings are independent");
}
