//! TLPI §31.3 — Thread-safe `strerror` via thread-specific data (`thread_local!`).
//!
//! The C version uses `pthread_key_create` / `pthread_getspecific` /
//! `pthread_setspecific` to give each thread its own `strerror` buffer.
//! In Rust, `thread_local!` is the idiomatic equivalent: the storage is
//! allocated per-thread on first access and freed when the thread exits.
//!
//! `thread_local!` with `RefCell<String>` closely mirrors the C TSD pattern:
//! the `RefCell` provides interior mutability (equivalent to writing into the
//! thread-specific buffer) without requiring `unsafe`.
//!
//! Usage: `strerror_tsd`
use std::cell::RefCell;

thread_local! {
    // Each thread gets its own String; no synchronisation required.
    static BUF: RefCell<String> = const { RefCell::new(String::new()) };
}

fn my_strerror(err: i32) -> String {
    BUF.with_borrow_mut(|buf| {
        *buf = std::io::Error::from_raw_os_error(err).to_string();
        buf.clone()
    })
}

fn main() {
    let str_main = my_strerror(libc::EINVAL);
    println!("Main thread has called strerror()");

    let handle = std::thread::spawn(|| {
        println!("Other thread about to call strerror()");
        let s = my_strerror(libc::EPERM);
        println!("Other thread: str = {s}");
        s
    });

    let str_other = handle.join().expect("thread panicked");
    println!("Main thread:  str = {str_main}");
    assert_ne!(str_main, str_other, "strings should differ");
    println!("TSD buffers are per-thread (independent)");
}
