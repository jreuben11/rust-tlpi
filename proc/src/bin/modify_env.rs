//! TLPI §6.4 — Modify the process environment: `setenv(3)`, `unsetenv(3)`.
//!
//! `setenv(3)` modifies the in-process copy of the environment. Changes are
//! inherited by child processes through `fork(2)` and `execve(2)`. In Rust,
//! `std::env::set_var` is `unsafe` in edition 2024 because concurrent reads of
//! `environ` from other threads would cause a data race; it is safe only when
//! the program is single-threaded or the caller holds an appropriate lock.
//! The environment is process-private — changes here do not affect the parent.
//!
//! Key syscalls: `setenv(3)`, `unsetenv(3)`, `getenv(3)`.
//!
//! Usage: `modify_env KEY=VALUE...`
use anyhow::Result;

/// Parse a `KEY=VALUE` spec into `(key, value)`, or error on missing `=`.
fn parse_spec(spec: &str) -> Result<(&str, &str)> {
    spec.split_once('=')
        .ok_or_else(|| anyhow::anyhow!("expected KEY=VALUE, got {spec:?}"))
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} KEY=VALUE...", args[0]);

    for spec in &args[1..] {
        let (key, val) = parse_spec(spec)?;
        // Rust 2024 makes `set_var` unsafe because the underlying `setenv(3)`
        // is not thread-safe: it may realloc `environ`, invalidating pointers
        // held by other threads calling `getenv(3)` concurrently.
        // SAFETY: this binary is intentionally single-threaded.
        unsafe { std::env::set_var(key, val) };
        println!("set {key}={val}");
    }

    println!("\nCurrent environment:");
    for (k, v) in std::env::vars() {
        println!("  {k}={v}");
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::parse_spec;

    #[test]
    fn test_parse_spec_splits_on_first_equals() {
        let (k, v) = parse_spec("FOO=bar").unwrap();
        assert_eq!(k, "FOO");
        assert_eq!(v, "bar");
    }

    #[test]
    fn test_parse_spec_value_may_contain_equals() {
        // Only the first '=' is the delimiter; value may contain further '='.
        let (k, v) = parse_spec("URL=http://x.com/a=b").unwrap();
        assert_eq!(k, "URL");
        assert_eq!(v, "http://x.com/a=b");
    }

    #[test]
    fn test_parse_spec_empty_value_is_valid() {
        let (k, v) = parse_spec("EMPTY=").unwrap();
        assert_eq!(k, "EMPTY");
        assert_eq!(v, "");
    }

    #[test]
    fn test_parse_spec_missing_equals_is_error() {
        assert!(parse_spec("NOEQUALSSIGN").is_err());
    }

    #[test]
    fn test_parse_spec_empty_string_is_error() {
        assert!(parse_spec("").is_err());
    }
}
