/// TLPI §5.11 — `close_range(2)` (Linux 5.9+).
///
/// Closes all open file descriptors from first to last (inclusive).
/// A common use case is closing all fds after `fork()` before `exec()`.
/// rustix 1.x does not expose `close_range`; we fall back to libc.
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

    // SAFETY: first and last are valid fd range; flags=0 is the non-CLOEXEC variant.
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
