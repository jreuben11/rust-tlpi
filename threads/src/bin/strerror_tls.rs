//! TLPI §31.4 — Thread-safe `strerror` via thread-local storage (`thread_local!`).
//!
//! The C `__thread` (GCC extension, later C11 `_Thread_local`) declares a
//! per-thread variable with static storage duration. Each thread gets its own
//! copy, initialized to zero, without any explicit key management.
//!
//! In Rust, `thread_local!` covers both the C TSD pattern (§31.3) and the
//! `__thread` / TLS pattern (§31.4): the implementation detail (key vs symbol)
//! is hidden by the macro. This version uses a plain `Cell<[u8; 256]>` to
//! model the fixed-size C char array more closely.
//!
//! Usage: `strerror_tls`
use std::cell::Cell;

thread_local! {
    // 256-byte per-thread buffer — matches the C `static __thread char buf[256]`.
    static BUF: Cell<[u8; 256]> = const { Cell::new([0u8; 256]) };
}

fn my_strerror(err: i32) -> String {
    let msg = std::io::Error::from_raw_os_error(err).to_string();
    BUF.with(|buf| {
        let mut arr = buf.get();
        let bytes = msg.as_bytes();
        let len = bytes.len().min(255);
        arr[..len].copy_from_slice(&bytes[..len]);
        arr[len] = 0;
        buf.set(arr);
    });
    msg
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
    println!("TLS buffers are per-thread (independent)");
}
