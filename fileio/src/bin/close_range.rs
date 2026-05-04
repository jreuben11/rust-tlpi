//! TLPI §5.11 — `close_range(2)` (Linux 5.9+): bulk fd closure.
//!
//! Before `close_range`, the common pattern for closing all inherited file
//! descriptors before `exec(2)` was to iterate from 3 to `sysconf(OPEN_MAX)` calling
//! `close(2)` on each — extremely slow if `OPEN_MAX` is large (e.g. 1048576).
//!
//! `close_range(first, last, flags)` closes all open fds in [first, last] in a
//! single syscall. With `CLOSE_RANGE_CLOEXEC` it instead sets the close-on-exec flag
//! on each fd rather than closing immediately, which is useful just before `exec`.
//!
//! Note: `rustix` 1.x does not yet expose `close_range`; we invoke the syscall
//! directly via `libc::syscall` as an escape hatch.
//!
//! Key syscalls: `close_range(2)`.
//! Usage: `close_range first-fd last-fd`
use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} first-fd last-fd", args[0]);

    let first: u32 = args[1]
        .parse()
        .context("first-fd must be an unsigned integer")?;
    let last: u32 = args[2]
        .parse()
        .context("last-fd must be an unsigned integer")?;
    anyhow::ensure!(first <= last, "need first <= last");

    // SAFETY: `SYS_close_range` takes (u32, u32, u32); the arguments are validated
    // above and flags=0 selects the plain-close variant (no `CLOSE_RANGE_CLOEXEC`).
    // The syscall closes every open fd in [first, last]; fds that are already closed
    // are silently ignored — unlike `close(2)`, which returns `EBADF`.
    let rc = unsafe { libc::syscall(libc::SYS_close_range, first, last, 0u32) };
    anyhow::ensure!(
        rc == 0,
        "close_range({first}, {last}): {}",
        std::io::Error::last_os_error()
    );

    println!("close_range({first}, {last}) succeeded");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
