//! TLPI §6.4 — `putenv(3)` semantics vs `setenv(3)`: overwrite and removal.
//!
//! `putenv(3)` places a `KEY=VALUE` string directly into `environ`, sharing
//! the caller's buffer (dangerous if the buffer is a stack variable). `setenv(3)`
//! copies the value, which is safer. This binary demonstrates the observable
//! behaviour (overwrite and remove) using Rust's `std::env`, which always
//! copies — matching `setenv(3)` semantics. The `remove_var` call corresponds
//! to `unsetenv(3)`, which removes the variable entirely from `environ`.
//!
//! Key syscalls: `setenv(3)`, `unsetenv(3)`, `putenv(3)`.
//!
//! Usage: `setenv`
fn main() {
    // SAFETY: single-threaded; no concurrent env readers.
    unsafe {
        // First call: equivalent to `setenv("DEMO_VAR", "first", 1)`.
        std::env::set_var("DEMO_VAR", "first");
        println!("DEMO_VAR={}", std::env::var("DEMO_VAR").unwrap_or_default());

        // Overwrite: `setenv` with `overwrite=1` replaces the existing value;
        // `putenv` with the same key would also replace it in-place.
        std::env::set_var("DEMO_VAR", "overwrite");
        println!(
            "DEMO_VAR={} (after overwrite)",
            std::env::var("DEMO_VAR").unwrap_or_default()
        );

        // `unsetenv(3)` removes the variable's entry from the `environ` array.
        std::env::remove_var("DEMO_VAR");
        println!(
            "DEMO_VAR={:?} (after remove)",
            std::env::var("DEMO_VAR").ok()
        );
    }
}
