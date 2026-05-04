//! TLPI §6.3 — `getenv(3)` and its thread-safety caveat.
//!
//! C's `getenv(3)` returns a pointer into the `environ` array. That pointer
//! becomes invalid if any thread subsequently calls `setenv(3)`, `unsetenv(3)`,
//! or `putenv(3)`, because those functions may reallocate `environ`. This is a
//! classic TOCTOU race in multi-threaded programs. Rust's `std::env::var`
//! returns an owned `String` (a heap copy), so callers can safely hold the
//! value without holding any reference to `environ` itself.
//!
//! Key concept: `getenv(3)` thread-safety, `environ` pointer stability.
//!
//! Usage: `t_getenv VAR...`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    for name in args.iter().skip(1) {
        match std::env::var(name) {
            Ok(val) => println!("{name}={val:?}"),
            Err(_) => println!("{name} is not set"),
        }
    }
    if args.len() == 1 {
        println!("Usage: {} VAR...", args[0]);
    }
}
