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
