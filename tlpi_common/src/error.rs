//! TLPI error-reporting helpers — equivalents of TLPI's `error_functions.c`.
//!
//! TLPI's C examples use a set of helper functions (`usageErr`, `cmdLineErr`,
//! `fatal`, `errMsg`, `errExit`) to print error messages and exit.  These Rust
//! equivalents use `impl fmt::Display` so they work with both `&str` and
//! `anyhow::Error` / `std::error::Error` chains.
//!
//! All functions flush stdout before writing to stderr to prevent interleaved
//! output when both streams are redirected to the same file.
//!
//! These are `#[cold]` because they only execute on error paths; the attribute
//! hints to LLVM that the caller's "not an error" branch is the hot path.
use std::fmt;
use std::io::Write as _;

/// Print `"Usage: {msg}"` to stderr and exit with status 1.
///
/// Equivalent to TLPI's `usageErr()`.
#[cold]
pub fn usage_err(msg: impl fmt::Display) -> ! {
    let _ = std::io::stdout().flush();
    eprintln!("Usage: {msg}");
    std::process::exit(1);
}

/// Print `"Command-line usage error: {msg}"` to stderr and exit with status 1.
///
/// Equivalent to TLPI's `cmdLineErr()`.
#[cold]
pub fn cmd_line_err(msg: impl fmt::Display) -> ! {
    let _ = std::io::stdout().flush();
    eprintln!("Command-line usage error: {msg}");
    std::process::exit(1);
}

/// Print `"ERROR: {msg}"` to stderr and exit with status 1.
///
/// Equivalent to TLPI's `fatal()`.
#[cold]
pub fn fatal(msg: impl fmt::Display) -> ! {
    let _ = std::io::stdout().flush();
    eprintln!("ERROR: {msg}");
    std::process::exit(1);
}
