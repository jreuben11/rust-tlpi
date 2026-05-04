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
/// Look up one environment variable and return a display string.
fn lookup_var(name: &str) -> String {
    std::env::var(name).map_or_else(
        |_| format!("{name} is not set"),
        |val| format!("{name}={val:?}"),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    for name in args.iter().skip(1) {
        println!("{}", lookup_var(name));
    }
    if args.len() == 1 {
        println!("Usage: {} VAR...", args[0]);
    }
}

#[cfg(test)]
mod tests {
    use super::lookup_var;

    #[test]
    fn test_lookup_var_known_variable() {
        // PATH is always set on Linux.
        let result = lookup_var("PATH");
        assert!(result.starts_with("PATH="), "got: {result}");
    }

    #[test]
    fn test_lookup_var_unset_variable() {
        let result = lookup_var("TLPI_TEST_VAR_THAT_CANNOT_EXIST_42");
        assert_eq!(result, "TLPI_TEST_VAR_THAT_CANNOT_EXIST_42 is not set");
    }

    #[test]
    fn test_lookup_var_value_is_debug_formatted() {
        // SAFETY: single-threaded test process; no concurrent env access.
        unsafe { std::env::set_var("TLPI_GETENV_TEST", "hello world") };
        let result = lookup_var("TLPI_GETENV_TEST");
        assert_eq!(result, r#"TLPI_GETENV_TEST="hello world""#);
        unsafe { std::env::remove_var("TLPI_GETENV_TEST") };
    }
}
