//! TLPI §6.3 — Iterate and display all environment variables.
//!
//! Every process inherits a copy of its parent's environment: a list of
//! `KEY=VALUE` strings passed to `execve(2)` or implicitly copied by `fork(2)`.
//! In C, these are accessed via the `environ` global pointer or `getenv(3)`.
//! Rust's `std::env::vars()` wraps `environ` and returns owned `String` pairs,
//! avoiding the lifetime and thread-safety issues of the raw C interface.
//!
//! Key concept: process environment (`environ` global, `getenv(3)`, `execve(2)`).
//!
//! Usage: `display_env`
fn main() {
    for (key, val) in std::env::vars() {
        println!("{key}={val}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_env_contains_path() {
        assert!(std::env::vars().any(|(k, _)| k == "PATH"));
    }
}
